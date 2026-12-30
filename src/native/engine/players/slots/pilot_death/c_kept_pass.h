/* Pilot death, part: the pass of every admitted step, the arming, and the probe's calls. */

#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (pass.rs, arm.rs) */
/* ---- The pass ---- */

static int pstart_pass(unsigned k, uint64_t tick); /* players/slots/pilot_start.h */
static void ptrv_first(uint64_t tick);              /* players/slots/pilot_travel.h */
/* The spacesuit X4's controller flies (X4's eject made it for its own player), or NULL. */
static unsigned char *pdeath_flown_suit(unsigned char *controller) {
    void *vtable = NULL;
    unsigned char *flown = NULL;
    if (!controller || !read_local(controller + 0x28, &flown, 8) || !flown ||
        !read_local(flown, &vtable, 8) || vtable != (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE))) {
        return NULL;
    }
    return flown;
}
/* The stay of slot 1: once X4's eject has put its player in a spacesuit, that suit is the slot's vehicle
 * through
 * the respawn's own seat (no new ship). Until then, or without a suit, the slot waits as before. 0: refused.
 * */
static int pdeath_stay_first(uint64_t tick, unsigned char *controller) {
    pdeath_slot *d = &pdeath_slots[0];
    uint64_t id = 0;
    unsigned cls = 0;
    if (d->state != PDEATH_DEAD || tick < d->dead_tick + PDEATH_SUIT_LAG) {
        return 1;
    }
    pvehk_control_of(pdeath_flown_suit(controller), &id, &cls);
    if (!id) {
        return 1;
    }
    d->ship = id;
    if (!pdeath_seat(1, controller)) {
        return 0;
    }
    pveh_in_suit = 1;
    ++d->stays;
    pdeath_event("stay", 1);
    pdeath_event("suit1", 1);
    return 1;
}
/* Slot 1 behind its new ship's teleport. X4 (0x7143c0) takes the helm for its player only where the ship's control room
 * is a cockpit with a player's seat (S and M ships); on a big ship's bridge it puts them at the bridge's transporter, on
 * foot, whatever is asked. Seated or on foot in the new ship: arrived. Neither: it waits. Rust: respawn.rs arrive_first. */
static int pdeath_arrive_first(uint64_t tick, unsigned char *controller) {
    pilot_slot *s = &pilot_slots[0];
    pdeath_slot *d = &pdeath_slots[0];
    const unsigned char *player = pveh_player_test ? pveh_player_test : pslot_p1 ? pslot_p1 : pnat_player();
    unsigned char life = 1, *ship = NULL;
    uint64_t id = 0;
    void *vtable = NULL;
    if (d->ship && controller) {
        if (!read_local(controller + 0x28, &ship, 8) || !ship || !read_local(ship + 8, &id, 8) || id != d->ship) {
            ship = NULL;
        }
        if (!ship && tick < d->seat_tick + PDEATH_ARRIVE_WAIT) {
            if (tick == d->seat_tick) {
                pdeath_event("wait", 1);
            }
            return 1;
        }
    } else if (d->ship) {
        const int walks = pfoot_armed && player && read_local(player + PDEATH_LIFECYCLE, &life, 1) && !life &&
                          (ship = pveh_ship_around(player)) != NULL && read_local(ship + 8, &id, 8) &&
                          id == d->ship && read_local(ship + PDEATH_LIFECYCLE, &life, 1) && !life &&
                          !(read_local(ship, &vtable, 8) && pnat_base &&
                            vtable == (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE)));
        if (walks) {
            s->runtime = d->ship;
            s->reversed = 1;
            s->renewed = 1;
            s->dead = 0;
            s->seen = 0;
            if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)) {
                s->dead = 1;
                return pdeath_fail("respawn_unresolved");
            }
            pnat_ship = s->object;
            pnat_controller = NULL;
            pstk_flight = *PNAT_U8(PNAT_FLIGHT);
            pstk_flight_known = 1;
            if (!pdeath_release_held()) {
                pdeath_event("held", 1); /* the rest at the next seat behind a death; no reason to stop */
            }
            pfoot_state = PFOOT_WALKING;
            pfoot_transition_tick = tick;
            d->suit_tick = 0;
            pveh_in_suit = 0;
            pdeath_walk_again();
            pdeath_lives(1);
            pdeath_event("foot", 1);
            return 1;
        }
        if (tick < d->seat_tick + PDEATH_ARRIVE_WAIT) {
            if (tick == d->seat_tick) {
                pdeath_event("wait", 1);
            }
            return 1;
        }
    }
    return pdeath_seat(1, controller);
}
/* Called from KillRecursive's spare_on_kill hook (0x3e525b) before a component or its children are marked
 * dying: if component is slot 1's U::Player or an ancestor of it, evacuate slot 1 via X4's emergency eject
 * (0x70efd0) and schedule deterministic respawn on the next pass. Returns 1 to spare a direct kill of p1. */
static int pdeath_kill_guard(unsigned char *component) {
    unsigned char life = 1;
    if (!pdeath_armed || pdeath_failed || !component) {
        return 0;
    }
    if (InterlockedCompareExchange(&pdeath_evacuating, 0, 0) != 0) {
        return 0;
    }
    unsigned char *const p1 = pdeath_player1();
    if (!p1 || !read_local(p1 + PDEATH_LIFECYCLE, &life, 1) || life) {
        return 0;
    }
    int found = 0, in_suit = pdeath_in_suit(1);
    unsigned char *cur = p1;
    for (unsigned depth = 0; cur && depth < 32; depth++) {
        if (!in_suit && pnat_base) {
            void *vt = NULL;
            if (read_local(cur, &vt, 8) && vt == (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE))) {
                in_suit = 1;
            }
        }
        if (cur == component) {
            found = 1;
            break;
        }
        unsigned char *parent = NULL;
        if (!read_local(cur + 0x70, &parent, 8)) {
            break;
        }
        cur = parent;
    }
    if (!found) {
        return 0;
    }
    if (!ui_thread || GetCurrentThreadId() == ui_thread) {
        pdeath_eject_fn eject = pdeath_eject_test
                                        ? pdeath_eject_test
                                        : (pdeath_pins_checked == 1 && image
                                                   ? (pdeath_eject_fn)(X4P(0x70efd0))
                                                   : NULL);
        if (eject) {
            int ok = 1;
            InterlockedExchange(&pdeath_evacuating, 1);
            __try {
                eject(p1, 1, 1, 1, 1);
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                ok = 0;
            }
            InterlockedExchange(&pdeath_evacuating, 0);
            if (ok) {
                InterlockedIncrement64(&pdeath_player_evacs);
            }
        }
    }
    InterlockedOr(&pdeath_player_killed_mask, 1L);
    if (in_suit || pdeath_delay) {
        InterlockedOr(&pdeath_player_killed_no_stay, 1L);
    }
    return component == p1;
}
/* A walking slot whose parked ship is another player's company's now (they gave it away) lets go of it in the first
 * pass behind the gift: a walker without a ship, where it stands. The ship's end and its guns are its new owner's
 * then (C twin of pass.rs given_turn). */
static void pdeath_given(unsigned k) {
    pslot_slot *x = &pslots[k];
    if (k < 2 || pilot_slots[k - 1].dead || pdeath_slots[k - 1].lost || pdeath_slots[k - 1].out || !x->walking ||
        !uitrade_ship_given(k, x->ship) || !pdeath_walks_on(k)) {
        return;
    }
    pdeath_event("given", k);
}
/* First thing in a pass, before the pieces that rely on the slot ships. */
static int pdeath_pass(uint64_t tick, unsigned char *controller) {
    uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    if (pdeath_failed) {
        return pdeath_fail(pdeath_why);
    }
    if (!pdeath_guard_installed && !pdeath_guard_install()) {
        return pdeath_fail("guard_install");
    }
    if (memcmp(X4B(pnat_base, PDEATH_GAME_OVER_CALL), pdeath_guard_patched, 5)) {
        return pdeath_fail("guard_lost");
    }
    if (tick <= take + 1 || tick > pilot_stop) {
        return 1;
    }
    for (unsigned k = 1; k <= pilot_slot_count; k++) {
        if (!(pstk_slot_mask >> (k - 1) & 1u)) {
            continue;
        }
        /* absent (hot join): its ship is nobody's until seated; a loss before either respawns (pslot_absent_lost_mask)
         * when pilot_death respawn is armed or stops at the seat (161) when respawn is disabled. */
        if (!pilot_slot_enrolled(k, tick) ||
            (pilot_slot_absent(k) && !pslots[k].seated && !pilot_slots[k - 1].dead &&
             !(pslot_absent_lost_mask >> (k - 1) & 1u))) {
            continue;
        }
        pilot_slot *s = &pilot_slots[k - 1];
        pdeath_slot *d = &pdeath_slots[k - 1];
        if (k >= 2 && (pslot_absent_lost_mask >> (k - 1) & 1u)) {
            pslot_absent_lost_mask &= ~(1u << (k - 1));
            d->no_stay = 1;
            if (!pdeath_die(k, tick)) {
                return 0;
            }
            if (pdeath_delay) {
                d->create_tick = tick;
                d->seat_tick = tick + PDEATH_SEAT_LAG;
            }
            pdeath_event("respawn", k);
        }
        pvehk_watch_row(k, tick);
        /* a save with X4's player in its own suit: slot 1 is in it from the start, as after an eject */
        if (k == 1 && tick == take + 2 && !pveh_in_suit && !s->dead && !d->lost && controller && pnat_ship) {
            if (pdeath_flown_suit(controller) == pnat_ship) {
                pveh_in_suit = 1;
                pdeath_event("suit1", 1);
                pvehk_watch_start(1, pnat_ship, tick);
            }
        }
        if (k == 1) {
            ptrv_first(tick);
        }
        if (k >= 2 && pstart[k].kind && !pstart_pass(k, tick)) {
            return 0;
        }
        if (d->suit_die_tick && tick >= d->suit_die_tick) {
            const unsigned method = d->suit_die_method;
            const int fast = d->suit_die_fast != 0;
            d->suit_die_tick = 0;
            d->suit_die_method = 0;
            d->suit_die_fast = 0;
            if (pdeath_in_suit(k)) {
                if (method && s->runtime) {
                    pdeath_cause_t *c = &pdeath_causes[k - 1];
                    c->tick = tick;
                    c->ship = s->runtime;
                    c->killer = 0;
                    c->method = method;
                    ++c->count;
                    InterlockedIncrement64(&pdeath_causes_noted);
                }
                d->no_stay = 1;
                if (!pdeath_die(k, tick)) {
                    return 0;
                }
                if (fast) {
                    if (pdeath_delay) {
                        d->create_tick = tick;
                        d->seat_tick = tick + PDEATH_SEAT_LAG;
                    }
                    pdeath_event("respawn", k);
                }
            }
        }
        {
            const LONG bit = (LONG)(1u << (k - 1));
            const LONG killed = InterlockedAnd(&pdeath_player_killed_mask, ~bit) & bit;
            const LONG no_stay = InterlockedAnd(&pdeath_player_killed_no_stay, ~bit) & bit;
            if (killed && !s->dead) {
                d->lost = 0;
                if (no_stay) {
                    d->no_stay = 1;
                }
                if (!pdeath_die(k, tick)) {
                    return 0;
                }
            }
        }
        if (k == 1 && pveh_left(s, d, tick, controller)) {
            continue; /* out of its spacesuit by a teleport into a ship: no death */
        }
        if (k == 1 && d->lost && !s->dead && !controller && pveh_aboard_until && tick <= pveh_aboard_until) {
            (void)pveh_aboard(s, d); /* ...and on foot in a ship by now */
        }
        /* the stay: out in its suit, its ship destroyed: no ship to return to; it stays where it is */
        if (k >= 2 && d->out == 2 && (pdeath_suit & PDEATH_SUIT_STAY) && d->home &&
            !pdeath_find(pdeath_map, d->home, 4)) {
            d->home = 0;
            ++d->gone;
            pdeath_event("homegone", k);
        }
        /* X4's entry check where its own player's flight byte keeps it off: a slot in its suit */
        if (k >= 2 && !s->dead && !d->lost && d->out == 2) {
            pvehk_dock_poll(k);
        }
        if (k >= 2 && d->out == 2) {
            const int taken = pvehk_taken(k, tick);
            if (taken < 0) {
                return 0;
            }
            if (taken) {
                continue;
            }
        } /* X4 took it home */
        pdeath_given(k);
        if (!s->dead && !d->lost &&
            (pdeath_dying(s) ||
             (k >= 2 && !s->resolved && pslots[k].seated && pslots[k].walking && !pslots[k].ship &&
              pslot_ship_dying(&pslots[k])) ||
             pdeath_wreck_lost(k, s))) { /* who is aboard decides: a death or a loss */
            if (!pdeath_gets_up(k)) {
                return 0;
            }
            if (pdeath_off_seat(k, controller) ? !pdeath_lose(k, tick) : !pdeath_die(k, tick)) {
                return 0;
            }
        }
        if (k >= 2 && d->out && !pvehk_pass(k, tick)) {
            return 0; /* through the airlock: into its suit, home again */
        }
        if (!s->dead) {
            continue;
        }
        if (k == 1 && (pdeath_suit & PDEATH_SUIT_STAY) && !d->no_stay && !pdeath_stay_first(tick, controller)) {
            return 0;
        }
        if (!s->dead) {
            continue; /* the stay: slot 1 in X4's eject suit */
        }
        if (pdeath_suit && k >= 2 && !d->no_stay && !pdeath_suit_pass(k, tick)) {
            return 0;
        }
        if (!pdeath_delay) {
            continue;
        }
        if (d->state == PDEATH_DEAD && tick >= d->create_tick && d->seat_tick < pilot_stop) {
            d->state = PDEATH_CREATING;
            pdeath_event("create", k);
        }
        if (d->state == PDEATH_CREATING && tick >= d->seat_tick &&
            !(k == 1 ? pdeath_arrive_first(tick, controller) : pdeath_seat(k, controller))) {
            return 0;
        }
    }
    pdeath_stage = pdeath_dead ? "dead" : "live";
    return 1;
}

/* ---- Arming ---- */

/* Arming (Lua, before the first tick, after gate.pilot_stock). delay 0: a dead slot stays dead. */
static int pdeath_arm_using(unsigned delay, int suit) {
    unsigned char *options = NULL;
    if (pdeath_armed) {
        return pdeath_delay == delay && pdeath_suit == suit ? 1 : pstk_arm_refuse("death_rerun");
    }
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK) {
        return pstk_arm_refuse("death_without_stock");
    }
    if (delay > PILOT_TICK_MAX) {
        return pstk_arm_refuse("death_delay");
    }
    if (!read_local(X4B(pnat_base, PNAT_OPTIONS), &options, 8) || !options) {
        return pstk_arm_refuse("death_options");
    }
    if (!pnat_fn.option(options + 0x118, "emergencyeject", 1)) {
        return pstk_arm_refuse("death_eject_off");
    }
    memset(pdeath_slots, 0, sizeof(pdeath_slots));
    memset(pdeath_held, 0, sizeof(pdeath_held));
    memset(pdeath_causes, 0, sizeof(pdeath_causes));
    memset(pdeath_cause_ships, 0, sizeof(pdeath_cause_ships));
    pdeath_causes_noted = pdeath_causes_elsewhere = 0;
    pdeath_delay = delay;
    pdeath_suit = suit;
    pdeath_dead = 0;
    pdeath_failed = 0;
    pdeath_stage = "armed";
    pdeath_why = "-";
    pdeath_event_length = 0;
    pdeath_events[0] = 0;
    pdeath_guard_installed = 0;
    pdeath_game_overs = 0;
    pdeath_player_killed_mask = 0;
    pdeath_player_killed_no_stay = 0;
    pdeath_evacuating = 0;
    pdeath_player_evacs = 0;
    pdeath_released = pdeath_retired = 0;
    pvehk_outs = pvehk_homes = pvehk_far = 0;
    pvehk_taken_in = 0;
    pvehk_weapons = 0;
    pvehk_equip_faults = 0;
    psuit_lists = psuit_launchers = 0;
    psuit_faults = 0;
    pslot_respawn_armed = delay ? 1 : 0;
    pslot_absent_lost_mask = 0;
    pdeath_armed = 1;
    return 1;
}
static int pdeath_arm(unsigned delay, int suit) {
    if (!pdeath_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("death_after_first_tick");
        }
        if (!pdeath_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_death:%x", pin_failed_rva);
            return 0;
        }
        pvehk_use_image();
        psuit_use_image();
    }
    return pdeath_arm_using(delay, suit);
}

/* ---- The probe's calls ---- */

/* gate.pilot_death_frame: what changed since the last call, "die:1,create:2,live:1". */
static const char *pdeath_take_events(void) {
    if (!pdeath_event_length) {
        return NULL;
    }
    pdeath_event_length = 0;
    return pdeath_events;
}
/* gate.pilot_death_suit: the MD answer; only for a slot waiting for one. */
static int pdeath_suit_ship(unsigned k, uint64_t runtime) {
    if (!pdeath_armed || !pdeath_suit || k < 2 || k > pilot_slot_count || !runtime ||
        !pdeath_slots[k - 1].suit_tick || pdeath_slots[k - 1].suit) {
        return 0;
    }
    pdeath_slots[k - 1].suit = runtime;
    return 1;
}
/* gate.pilot_death_ship: the MD answer; only for a slot waiting for one. */
static int pdeath_ship(unsigned k, uint64_t runtime) {
    if (!pdeath_armed || k < 1 || k > pilot_slot_count || !runtime ||
        pdeath_slots[k - 1].state != PDEATH_CREATING || pdeath_slots[k - 1].ship) {
        return 0;
    }
    pdeath_slots[k - 1].ship = runtime;
    return 1;
}
/* Schedule a spacesuit death (oxygen / hull floor) or /respawn for slot k at `due`. */
static int pdeath_suit_die(unsigned k, uint64_t due, unsigned method, int fast) {
    if (!pdeath_in_suit(k) || !due || due <= stats.issued) {
        return 0;
    }
    if (fast && !pdeath_delay) {
        return 0;
    }
    pdeath_slot *d = &pdeath_slots[k - 1];
    if (d->suit_die_tick && (!fast || due >= d->suit_die_tick)) {
        return 0;
    }
    d->suit_die_tick = due;
    d->suit_die_method = method;
    d->suit_die_fast = fast ? 1u : 0u;
    return 1;
}
#endif
