/* Pilot death, part: a slot's death or loss, its suit after a death, and its seat in a new ship. */

/* ---- Held inputs ---- */

/* What a slot 1 record left held (states and ranges): released at the seat, on every client. */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static unsigned char pdeath_held[2][512];
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (dying.rs) */
static void pdeath_note(const pstk_event *x) {
    if ((x->kind == PSTK_STATE || x->kind == PSTK_RANGE) && x->id < 512) {
        pdeath_held[x->kind == PSTK_RANGE][x->id] = x->value != 0;
    }
}
static int pdeath_release_held(void) {
    unsigned char *map = pnat_input + 0x63e0;
    for (unsigned kind = 0; kind < 2; kind++) {
        for (unsigned id = 0; id < 512; id++) {
            if (!pdeath_held[kind][id]) {
                continue;
            }
            unsigned which = kind ? PSTK_RANGE : PSTK_STATE;
            const pstk_event release = {(unsigned char)which, (uint16_t)id, 0};
            if (!pstk_replay_handlers_ok(map, &release)) {
                return 0;
            }
            pstk_replay_walk(map + 0x40 * which, which, (int)id, 0);
            pdeath_held[kind][id] = 0;
        }
    }
    return 1;
}

/* ---- A death or a loss ---- */

/* The slot's ship is going or gone; a ship that resolved once and a registry that no longer knows it,
 * or a hull at zero (518210's own test), or X4 taking it away with its hull whole, as a script's destroy
 * order does (its life byte is no longer 0 while the registry still knows it). */
static int pdeath_dying(const pilot_slot *s) {
    double hull = 1.0;
    unsigned char life = 0;
    if (!s->seen) {
        return 0;
    }
    if (!s->found) {
        return 1;
    }
    if (x4_component_read_lifecycle_at(s->found, &life, 1) && life) {
        return 1;
    }
    return read_local(s->found + PDEATH_HULL, &hull, 8) && fabs(hull) < PDEATH_HULL_EPSILON;
}
static int pdeath_in_suit(unsigned k) {
    if (!pdeath_armed || k < 1 || k > pilot_slot_count) {
        return 0;
    }
    if (pilot_slots[k - 1].dead || pdeath_slots[k - 1].lost) {
        return 0;
    }
    return k == 1 ? pveh_in_suit != 0 : pdeath_slots[k - 1].out == 2;
}
static int pdeath_die(unsigned k, uint64_t tick) {
    pilot_slot *s = &pilot_slots[k - 1];
    pdeath_slot *d = &pdeath_slots[k - 1];
    const int in_suit_now = k == 1 ? (pveh_in_suit != 0) : (d->out == 2 || d->in_suit != 0);
    const int skip_stay = in_suit_now || d->no_stay != 0;
    pdeath_cause_ships[k - 1] = s->runtime; /* its KillEvent may come after this pass (the death lines) */
    if (k == 1) {
        /* the stock callback's half of leaving flight control, on every client (pstk_space only records) */
        if (pstk_flight) {
            double now = 0;
            if (!pnat_fn.time(&now)) {
                return pdeath_fail("die_time");
            }
            pstk_space_replay(0, now);
        }
        pstk_flight = 0;
        pstk_flight_known = 1;
        pnat_controller = NULL;
        pnat_ship = NULL;
        pfoot_void_leave(tick); /* a GET_UP X4 had not taken yet: the eject took the player into its suit */
        pveh_in_suit = 0;
        d->suit_tick = 0;
    } else {
        pslot_slot *x = &pslots[k];
        unsigned char *const suit = x->ship;
        unsigned char lifecycle = 1;
        const int suit_live = in_suit_now && suit && s->found == suit &&
                              read_local(suit + PDEATH_LIFECYCLE, &lifecycle, 1) && !lifecycle;
        if (!pfbody_release_slot(k)) {
            pdeath_why = pfbody_why;
            return 0;
        } /* the body off its room before the seat ends */
        if (x->seated) {
            lifecycle = 1;
            if (s->found == x->ship && read_local(x->ship + PDEATH_LIFECYCLE, &lifecycle, 1) && !lifecycle &&
                pslot_controller_has(x->ship, 0, x->controller) == 1) {
                if (!pslot_release(k)) {
                    pdeath_why = pslot_why;
                    return 0;
                }
                ++pdeath_released;
            } else {
                pslot_retire(k);
                ++pdeath_retired;
            }
        }
        if (suit_live) {
            void **vtable = NULL;
            double now = 0;
            if (pnat_fn.time(&now) && read_local(suit, &vtable, 8) && vtable) {
                ((hitn_kill_fn)vtable[PDEATH_KILL_SLOT])(suit, PDEATH_KILL_REMOVED, NULL, now);
            }
        }
        if (in_suit_now) {
            d->in_suit = 0;
            d->suit_tick = 0;
            d->suit = 0;
            d->out = 0;
            d->home = 0;
            d->ask = d->ranged = 0;
            d->dock_tick = 0;
            d->arrive = 0;
            d->arrive_room = NULL;
        }
        pstk_slot_frames[k - 1].flight = 0;
        pstk_slot_frames[k - 1].flight_known = 1;
        if (k == pres_slot) {
            pres_anchor_home();
            pres_target_set = 0;
            pres_local_target = 0;
            pview_slot_target = 0;
        }
    }
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[k - 1], k);
        memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]));
    }
    s->dead = 1;
    s->resolved = 0;
    s->object = s->agent = s->solver = NULL;
    s->player = 0;
    pdeath_dead |= 1u << (k - 1);
    d->state = PDEATH_DEAD;
    d->dead_tick = tick;
    ++d->deaths;
    d->ship = 0;
    d->suit_die_tick = 0;
    d->suit_die_method = 0;
    d->suit_die_fast = 0;
    d->no_stay = (unsigned)skip_stay;
    if (pdeath_delay) {
        d->create_tick = tick + pdeath_delay;
        d->seat_tick = d->create_tick + PDEATH_SEAT_LAG;
    }
    pdeath_event("die", k);
    if (pdeath_suit && k >= 2 && !skip_stay) {
        d->suit_tick = tick + PDEATH_SUIT_LAG;
        d->suit = 0;
        d->in_suit = 0;
        pdeath_event("suit", k);
    }
    return 1;
}
/* The slot is not aboard: slot 1 off its seat with no PlayerController, slot k walking
 * (pilot_foot_slots.h). */
static int pdeath_off_seat(unsigned k, const unsigned char *controller) {
    if (k == 1) {
        return pfoot_armed && pfoot_state != PFOOT_SEATED && pfoot_state != PFOOT_DOCKED &&
               pfoot_state != PFOOT_POST && !controller; /* docked or at a post: aboard, in its seat */
    }
    return pslots[k].seated && pslots[k].walking;
}
/* C twin of wreck.rs (its switch is the library's alone): a large ship that was destroyed is a wreck, known under its number,
 * its life byte 0, its state not. For a player on foot or at a post of another ship that is the loss of his own. */
static volatile LONG64 pdeath_wrecks, pdeath_risen, pdeath_refused;
static int pdeath_other_post(unsigned k) {
    const pslot_slot *x = &pslots[k];
    uint32_t state = 1;
    unsigned char life = 1;
    return x->seated && !x->walking && x->aboard && read_local(x->aboard + X4_CAM_CULL_COMP_STATE_OFFSET, &state, 4) &&
           !state && x4_component_read_lifecycle_at(x->aboard, &life, 1) && !life;
}
static int pdeath_wreck_lost(unsigned k, const pilot_slot *s) {
    uint32_t state = 0;
    if (k < 2 || !pslots[k].seated || !pslots[k].ship || !(pslots[k].walking || pdeath_other_post(k)) || !s->seen ||
        !s->found || !read_local(s->found + X4_CAM_CULL_COMP_STATE_OFFSET, &state, 4) || state != 1) { /* 1: a wreck */
        return 0;
    }
    InterlockedIncrement64(&pdeath_wrecks);
    return 1;
}
static int pfslot_lost_rise(unsigned k); /* players/on_foot/pilot_foot_slots/owner.h */
/* Who sits at a post of another ship gets up before the loss. 0: it failed. Refused (2), it sits there: the death. */
static int pdeath_gets_up(unsigned k) {
    if (k < 2 || !pdeath_other_post(k)) {
        return 1;
    }
    const int rise = pfslot_lost_rise(k);
    if (!rise) {
        pdeath_why = pfoot_why;
        return 0;
    }
    if (rise == 2) {
        InterlockedIncrement64(&pdeath_refused);
        pdeath_event("refused", k);
        return 1;
    }
    InterlockedIncrement64(&pdeath_risen);
    return 1;
}
/* Walking slot k lets go of its parked ship and stays where it stands: a walker without a ship. 0 and nothing changed when
 * it stands in that ship (C twin of dying.rs walks_on). */
static int uics_under(const unsigned char *component,
                      const unsigned char *ship); /* presentation/ui/menus/ui_compslot.h */
static void pvehk_no_ship(unsigned k);            /* c_kept_airlock.h */
static int pdeath_walks_on(unsigned k) {
    pslot_slot *x = &pslots[k];
    if (!x->walking || !x->ship || uics_under(pslot_at(x), x->ship) || !pslot_let_go(k)) {
        return 0;
    }
    pvehk_no_ship(k);
    pstk_slot_frames[k - 1].flight = 0;
    pstk_slot_frames[k - 1].flight_known = 1;
    return 1;
}
/* Its ship went while the slot was off its seat: the loss of an asset, not a death. */
static int pdeath_lose(unsigned k, uint64_t tick) {
    pilot_slot *s = &pilot_slots[k - 1];
    pdeath_slot *d = &pdeath_slots[k - 1];
    pdeath_cause_ships[k - 1] = s->runtime;
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[k - 1], k);
        memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]));
    }
    d->lost = 1;
    ++d->losses;
    d->ship = 0;
    pdeath_event("lost", k);
    if (k == 1) {
        pnat_ship = NULL;
        return 1;
    } /* X4's player walks on; pilot_resolve finds no ship each pass */
    /* Slot k stands somewhere else: it walks on as X4's player does, unless its place goes in the same step. */
    if (pdeath_walks_on(k) && !pslot_ship_dying(&pslots[k])) {
        d->lost = 0;
        pdeath_event("walkson", k);
        return 1;
    }
    /* Slot k: the walk in the seat room's frame ends before that room goes; then the seat's pointers. */
    pfslot_lose(k);
    if (!pfbody_release_slot(k)) {
        pdeath_why = pfbody_why;
        return 0;
    } /* none while it walks (parked); for the order */
    if (!pslot_release(k)) {
        pdeath_why = pslot_why;
        return 0;
    }
    pstk_slot_frames[k - 1].flight = 0;
    pstk_slot_frames[k - 1].flight_known = 1;
    if (k == pres_slot) {
        pres_anchor_home();
        pres_target_set = 0;
        pres_local_target = 0;
        pview_slot_target = 0;
    }
    /* Stranded: what a dead slot without a suit is, until a respawn seats it. */
    s->dead = 1;
    s->resolved = 0;
    s->object = s->agent = s->solver = NULL;
    s->player = 0;
    pdeath_dead |= 1u << (k - 1);
    d->state = PDEATH_DEAD;
    d->dead_tick = tick;
    if (pdeath_delay) {
        d->create_tick = tick + pdeath_delay;
        d->seat_tick = d->create_tick + PDEATH_SEAT_LAG;
    }
    if (pdeath_suit & PDEATH_SUIT_STAY) { /* the stay: into a suit at the place of the loss, as a death's */
        d->suit_tick = tick + PDEATH_SUIT_LAG;
        d->suit = 0;
        d->in_suit = 0;
        pdeath_event("suit", k);
    }
    return 1;
}

/* ---- The suit and the new ship ---- */

/* A dead slot k: into the suit MD built, on every client at the same tick. */
static int pdeath_suit_pass(unsigned k, uint64_t tick) {
    pslot_slot *x = &pslots[k];
    pdeath_slot *d = &pdeath_slots[k - 1];
    if (d->in_suit) {
        /* Not by a hit (minimum hull). The seat ends, the slot stays dead: slot 1's view again. */
        if (x->seated && pdeath_find(pdeath_map, x->runtime, 4) != x->ship) {
            pslot_retire(k);
            d->in_suit = 0;
            pdeath_event("nosuit", k);
        }
        return 1;
    }
    if (!d->suit_tick || tick < d->suit_tick) {
        return 1;
    }
    d->suit_tick = 0;
    if (!d->suit) {
        return pdeath_fail("suit_no_ship");
    }
    unsigned char *suit = pdeath_find(pdeath_map, d->suit, 4);
    if (!suit) {
        return pdeath_fail("suit_gone");
    }
    pvehk_equip(k, suit); /* its weapon groups and bombs, as X4's eject gives them */
    if (!pslot_seat_ship(k, suit)) {
        pdeath_why = pslot_why;
        return 0;
    }
    d->in_suit = 1;
    pdeath_event("insuit", k);
    if (pdeath_suit & PDEATH_SUIT_STAY) {
        /* The stay: the suit is the slot's own vehicle now, as after its airlock: alive in it, out of a ship
         * with no
         * home, its controls MD's. The respawn's scheduled ticks then never come (a living slot has none). */
        pilot_slot *s = &pilot_slots[k - 1];
        s->runtime = d->suit;
        s->reversed = 1;
        s->renewed = 1;
        s->dead = 0;
        s->seen = 0;
        if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)) {
            return pdeath_fail("stay_unresolved");
        }
        pdeath_dead &= ~(1u << (k - 1));
        d->state = PDEATH_ALIVE;
        d->lost = 0;
        d->in_suit = 0;
        d->home = 0;
        d->out = 2;
        ++d->stays;
        pvehk_control(k, 1);
        pdeath_event("stay", k);
    }
    return 1;
}
/* The new life's record. */
static void pdeath_lives(unsigned k) {
    pdeath_slot *d = &pdeath_slots[k - 1];
    memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]));
    pdeath_dead &= ~(1u << (k - 1));
    d->no_stay = 0;
    d->suit_die_tick = 0;
    d->suit_die_method = 0;
    d->suit_die_fast = 0;
    d->state = PDEATH_ALIVE;
    ++d->respawns;
    d->lost = 0; /* a stranded slot has a ship again */
    pdeath_event("live", k);
}
/* The walking context's edge once more, where the replayed state is not this client's own X4 player's: X4 raised it at the
 * new ship's teleport, and a dead slot's records are thrown away. */
static void pdeath_walk_again(void) {
    if (pstk_capturing && pstk_capture_slot == 1 && pfoot_armed && pfoot_local_fp >= 0 &&
        !pfoot_local_fp != !pfoot_on &&
        pstk_record_event(PSTK_SPACE, PFOOT_CONTEXT, pfoot_local_fp ? 1u : 0u)) {
        InterlockedIncrement64(&pfoot_edges_recorded);
    }
}
/* create+lag: the ship MD built is the slot's now. */
static int pdeath_seat(unsigned k, unsigned char *controller) {
    pilot_slot *s = &pilot_slots[k - 1];
    pdeath_slot *d = &pdeath_slots[k - 1];
    unsigned char *back = NULL;
    if (!d->ship) {
        return pdeath_fail("respawn_no_ship");
    }
    if (k >= 2 && (d->in_suit || d->out == 2)) {
        /* Out of the suit first, and it goes as the player's old suit goes after a teleport (7052f0). */
        unsigned char *suit = pslots[k].ship;
        unsigned char lifecycle = 1;
        const int live = suit && pdeath_find(pdeath_map, pslots[k].runtime, 4) == suit &&
                         read_local(suit + PDEATH_LIFECYCLE, &lifecycle, 1) && !lifecycle;
        void **vtable = NULL;
        double now = 0;
        if (!pfbody_release_slot(k)) {
            pdeath_why = pfbody_why;
            return 0;
        } /* a dead slot has no body; for the order (pvehk_pass) */
        if (pslots[k].seated) {
            if (live && pslot_controller_has(suit, 0, pslots[k].controller) == 1) {
                if (!pslot_release(k)) {
                    pdeath_why = pslot_why;
                    return 0;
                }
            } else {
                pslot_retire(k);
            }
        }
        d->in_suit = 0;
        d->out = 0;
        d->home = 0;
        d->suit = 0;
        d->ask = d->ranged = 0;
        d->dock_tick = 0;
        d->arrive = 0;
        d->arrive_room = NULL;
        if (live && pnat_fn.time(&now) && read_local(suit, &vtable, 8) && vtable) {
            ((hitn_kill_fn)vtable[PDEATH_KILL_SLOT])(suit, PDEATH_KILL_REMOVED, NULL, now);
        }
    }
    s->runtime = d->ship;
    s->reversed = 1;
    s->renewed = 1;
    s->dead = 0;
    s->seen = 0;
    if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)) {
        s->dead = 1;
        return pdeath_fail("respawn_unresolved");
    }
    if (k == 1) {
        if (!controller || !read_local(controller + 0x28, &back, 8) || back != s->object) {
            s->dead = 1;
            s->resolved = 0;
            s->object = NULL;
            return pdeath_fail("respawn_not_in_control");
        }
        pnat_controller = controller;
        pnat_ship = s->object;
        pstk_flight = *PNAT_U8(PNAT_FLIGHT);
        pstk_flight_known = 1;
        if (!pdeath_release_held()) {
            return pdeath_fail("respawn_foreign_handler");
        }
    } else {
        pstk_slot_frames[k - 1].flight = 0;
        pstk_slot_frames[k - 1].flight_known = 1;
        if (!pslot_seat(k)) {
            pdeath_why = pslot_why;
            return 0;
        }
    }
    if (k == 1) {
        d->suit_tick = 0;
        pveh_in_suit = 0;
        pdeath_walk_again();
    }
    /* The local controls stayed active through the death: the edge the new flight control needs. */
    if (pstk_capturing && pstk_capture_slot == k && pstk_local_active == 1) {
        pstk_record_event(PSTK_SPACE, 8, 1u);
    }
    pdeath_lives(k);
    return 1;
}
#endif
