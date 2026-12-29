/* Pilot death, part: slots 2..N through the airlock into a suit, and X4's own way back into a ship. */

/* ---- Slots 2..N through the airlock ---- */

/* At the apply of slot k's airlock action the slot is marked leaving. MD builds a suit at the ship it stands in
 * (pvehk_leaves), and PDEATH_SUIT_LAG ticks later every client ends the walk and seats P_k in the suit. Its own
 * ship is its home, also when it left another one. The way back is X4's own: its dock key or dock request in the suit reaches X4's handlers in its
 * scope. The pass notices what X4 did (the suit docked, or P_k taken in) and seats the slot in its home, or
 * aboard a ship of its own faction. Needs native_gate_pilot_death_suit.
 * Status: airlock=outs/homes/dock keys/weapons/faults, taken=, d<k>=.../out1 or /out2. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_HOME_RANGE 1000.0
#endif
/* ticks after a suited slot's dock key in which X4 taking its player in is looked for */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_DOCK_WINDOW 900u
#endif
/* C users before its owner: this module, pilot_foot_slots (take.h), and pilot_teleport (board.h) */
#if !defined(X4MP_RUST_PILOT_DEATH) || !defined(X4MP_RUST_PILOT_FOOT_SLOTS) ||                                 \
        !defined(X4MP_RUST_PILOT_TELEPORT)
static int uics_under(const unsigned char *component,
                      const unsigned char *ship); /* presentation/ui/menus/ui_compslot.h */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls it before its owner */
static void pfbody_place_seat(unsigned k); /* players/on_foot/pilot_foot_body.h: P_k's place for MD */
#endif
/* The ship slot k, on foot, leaves into a suit: the one it stands in, which need not be its own (another ship of
 * its company, X4's own player walks out beside that one); its own where no ship is around it. Both builds. */
static unsigned char *pvehk_leaves(unsigned k) {
    unsigned char *const here = pfslot_ship_of(pslot_at(&pslots[k]));
    return here ? here : pslots[k].ship;
}
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static uint64_t pvehk_outs, pvehk_homes, pvehk_far;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (airlock.rs) */
static int pvehk_suited(unsigned k) {
    return pdeath_armed && k >= 2 && k <= pilot_slot_count && pdeath_slots[k - 1].out == 2 &&
           !pilot_slots[k - 1].dead;
}
static int pvehk_may(unsigned k);
static int pvehk_ask(unsigned k, uint64_t tick);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls it before its owner */
static int ptele_undock_key(unsigned k); /* players/slots/pilot_teleport.h: UNDOCK on foot, as X4's 71b190 */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (airlock.rs) */
/* Slot k's replayed action key or dock request: 1 = it is this module's (the caller leaves X4's handler out).
 * In its suit GET_UP is void and the dock keys are X4's (0; the tick is noted). Walking, UNDOCK is X4's own
 * on-foot undock (players/slots/pilot_teleport.h) and DOCK_ACTION nothing: a walking player controls no
 * ship. */
static int pvehk_home_key(unsigned k, unsigned id) {
    if (id != PFOOT_GET_UP && id != 0xafu && id != 0xd3u) {
        return 0;
    }
    if (pvehk_suited(k)) {
        if (id == PFOOT_GET_UP) {
            return 1;
        }
        pdeath_slots[k - 1].dock_tick = stats.issued;
        ++pvehk_far;
        return 0;
    }
    if (id != PFOOT_GET_UP && k >= 2 && k <= pilot_slot_count && pslots[k].seated && pslots[k].walking) {
        return id == 0xd3u ? ptele_undock_key(k) : 1;
    }
    return 0;
}
/* gate.pilot_death_home(slot): the ship a slot in its suit left; gate.pilot_death_range(slot, meters): the
 * probe's distance between the suit and that ship (negative: none, another sector). */
static uint64_t pvehk_home(unsigned k) {
    return pvehk_suited(k) ? pdeath_slots[k - 1].home : 0;
}
static int pvehk_range(unsigned k, double meters) {
    if (!pvehk_suited(k) || !isfinite(meters)) {
        return 0;
    }
    pdeath_slots[k - 1].ranged = meters >= 0;
    pdeath_slots[k - 1].range = meters;
    return 1;
}
/* Slot k may leave now: alive, walking in its ship, not on its way out already. */
static int pvehk_may(unsigned k) {
    if (!pdeath_armed || !pdeath_suit || k < 2 || k > pilot_slot_count) {
        return 0;
    }
    return !pilot_slots[k - 1].dead && !pdeath_slots[k - 1].lost && !pdeath_slots[k - 1].out &&
           pslots[k].seated && pslots[k].walking;
}
/* The apply of slot k's airlock action. */
static int pvehk_ask(unsigned k, uint64_t tick) {
    if (!pvehk_may(k)) {
        return 0;
    }
    pdeath_slot *d = &pdeath_slots[k - 1];
    d->out = 1;
    d->suit = 0;
    d->suit_tick = tick + PDEATH_SUIT_LAG;
    pdeath_event("out", k);
    return 1;
}
/* X4 kills `killed` (inside the step, on any thread X4 kills on). Is it the ship slot k stands or sits in,
 * and not its own, the slot goes into a suit where that ship was, as X4 throws its own player out: noted here
 * with the ship's ID, asked for by the next pass. Its own ship's end is the death pass's. The ship is asked
 * for before its rooms, and a ship that was shot has no mark of its end yet at that time; one that lives on
 * while X4 takes a room of it away is never asked for, and nobody is thrown out. */
static void pvehk_thrown_out(unsigned k, unsigned char *killed) {
    pdeath_slot *d = k >= 2 && k <= pilot_slot_count ? &pdeath_slots[k - 1] : NULL;
    uint64_t id = 0;
    if (!d || !pdeath_armed || !pdeath_suit || !pslots[k].seated || pilot_slots[k - 1].dead || d->lost ||
        d->out || !pslots[k].ship) {
        return;
    }
    unsigned char *const ship = pveh_ship_from(pslot_at(&pslots[k]));
    if (!ship || ship != killed || ship == pslots[k].ship ||
        !x4_component_read_runtime_id_at(ship, &id, 8) || !id) {
        return;
    }
    d->out = d->ask = 1;
    d->suit = 0;
    d->suit_tick = UINT64_MAX; /* none due until the pass has asked */
    d->home = id;
}
/* Slot k is on its way out of a ship that was shot down around it. */
static int pvehk_thrown(unsigned k) {
    return pdeath_slots[k - 1].out == 1 && pdeath_slots[k - 1].ask;
}
/* Slot k, alive and off any seat, into the ship `runtime` (its suit, its home), as the respawn's seat. */
/* standing: the seat is the board's (players/slots/pilot_teleport.h), stood up at once: no flight control
 * edge. */
static int pvehk_seat_as(unsigned k, uint64_t runtime, const char *event, int standing) {
    pilot_slot *s = &pilot_slots[k - 1];
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[k - 1], k);
        memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]));
    }
    s->runtime = runtime;
    s->reversed = 1;
    s->renewed = 1;
    s->dead = 0;
    s->seen = 0;
    if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)) {
        return pdeath_fail("vehicle_unresolved");
    }
    pstk_slot_frames[k - 1].flight = 0;
    pstk_slot_frames[k - 1].flight_known = 1;
    if (!pslot_seat(k)) {
        pdeath_why = pslot_why;
        return 0;
    }
    pfbody_place_seat(k); /* P_k's place for MD from this tick on */
    /* The local controls stayed active through the change: the edge the new flight control needs. */
    if (!standing && pstk_capturing && pstk_capture_slot == k && pstk_local_active == 1) {
        pstk_record_event(PSTK_SPACE, 8, 1u);
    }
    pdeath_event(event, k);
    return 1;
}
static int pvehk_seat(unsigned k, uint64_t runtime, const char *event) {
    return pvehk_seat_as(k, runtime, event, 0);
}
/* pilot_slots[k - 1] names no ship: the slot is alive and on foot without one. */
static void pvehk_no_ship(unsigned k) {
    pilot_slot *s = &pilot_slots[k - 1];
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[k - 1], k);
        memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]));
    }
    s->runtime = 0;
    s->object = NULL;
    s->found = NULL;
    s->agent = NULL;
    s->solver = NULL;
    s->resolved = 0;
    s->player = 0;
    s->dead = 0;
    s->seen = 0;
}
/* Slot k, alive and off any seat, placed on foot in `room` without claiming pilot_slots[k - 1] or
 * assigning pslots[k].ship (keeps host ship ownership and pilot-seat locks intact). */
static int pvehk_seat_room(unsigned k, unsigned char *room, const char *event) {
    pvehk_no_ship(k);
    pstk_slot_frames[k - 1].flight = 0;
    pstk_slot_frames[k - 1].flight_known = 1;
    if (!pslot_seat_room(k, room)) {
        pdeath_why = pslot_why;
        return 0;
    }
    pfbody_place_seat(k);
    pdeath_event(event, k);
    return 1;
}
#endif
/* C users before its owner: this module and players/on_foot/pilot_foot_slots (take.h, posts.h) */
#if !defined(X4MP_RUST_PILOT_DEATH) || !defined(X4MP_RUST_PILOT_FOOT_SLOTS)
static void *uitrade_owner(void *object); /* presentation/ui/menus/ui_trade.h */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static int (*pvehk_owner_test)(unsigned char *ship); /* tests: 1 = the slot's faction owns it */
#endif
/* Only a pilot at the controls prevents boarding. A walker aboard still leaves the seat free. */
#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls it before its owner */
static int pfslot_at_controls(unsigned j, unsigned char *ship);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (airlock.rs) */
static int pvehk_others_ship(unsigned k, unsigned char *ship) {
    uint64_t id = 0;
    if (!ship || !read_local(ship + 8, &id, 8) || !id) {
        return 0;
    }
    for (unsigned j = 1; j <= pilot_slot_count && j <= PILOT_SLOTS; j++) {
        if (j == k) {
            continue;
        }
        if (pfslot_at_controls(j, ship)) {
            return 1;
        }
    }
    return 0;
}
/* The ship X4 put slot k's suited player into when it is not the one it left: the room's ship, not the suit,
 * not under it, the slot's own faction's and with free controls. NULL: none of these. */
static unsigned char *pvehk_aboard_of(unsigned k, unsigned char *ship, const unsigned char *home) {
    unsigned char *const suit = pslots[k].ship;
    uint64_t id = 0;
    if (!ship || ship == home || !suit || ship == suit || uics_under(ship, suit) ||
        !read_local(ship + 8, &id, 8) || !id) {
        return NULL;
    }
    /* the slot's own faction's only: X4 lets a suit into an NPC's ship too */
    if (!pvehk_owner_test && uitrade_owner(ship) != uitrade_owner(suit)) {
        return NULL;
    }
    if (pvehk_owner_test && !pvehk_owner_test(ship)) {
        return NULL;
    }
    if (pvehk_others_ship(k, ship)) {
        return NULL;
    }
    return ship;
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static unsigned char *(*pvehk_aboard_test)(unsigned k,
                                           unsigned char *room); /* tests: in place of the answer */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (airlock_pass.rs) */
static unsigned char *pvehk_aboard(unsigned k, unsigned char *room, const unsigned char *home) {
    if (pvehk_aboard_test) {
        return pvehk_aboard_test(k, room);
    }
    return room ? pvehk_aboard_of(k, pveh_ship_from(room), home) : NULL;
}
static int pvehk_pass(unsigned k, uint64_t tick) {
    pslot_slot *x = &pslots[k];
    pilot_slot *s = &pilot_slots[k - 1];
    pdeath_slot *d = &pdeath_slots[k - 1];
    if (s->dead || d->lost) { /* its ship went first: the loss's or the death's way, no suit of this kind */
        if ((d->lost && d->out == 1) || (pvehk_thrown(k) && d->suit_tick == UINT64_MAX)) {
            d->suit_tick = 0;
            d->suit = 0;
        }
        d->out = 0;
        d->home = 0;
        d->ask = d->ranged = 0;
        d->dock_tick = 0;
        d->arrive = 0;
        d->arrive_room = NULL;
        return 1;
    }
    if (d->out == 1) {
        if (d->ask == 1) { /* the ship around it was shot down in the step before: MD's suit where it was */
            d->ask = 2;
            d->suit_tick = tick + PDEATH_SUIT_LAG;
            pdeath_event("thrown", k);
            return 1;
        }
        if (!d->suit_tick || tick < d->suit_tick) {
            return 1;
        }
        const int thrown = pvehk_thrown(k);
        unsigned char *suit = d->suit ? pdeath_find(pdeath_map, d->suit, 4) : NULL;
        d->suit_tick = 0;
        if (!suit || !x->seated || !(x->walking || thrown)) {
            d->out = 0;
            d->suit = 0;
            if (thrown) {
                d->home = 0;
                d->ask = 0;
            }
            pdeath_event("noout", k);
            return 1;
        }
        const uint64_t home = x->runtime;
        unsigned char *const left_ship = pvehk_leaves(k);
        uint64_t left_object = 0, left_room = 0;
        pvehk_where(k, &left_object, &left_room);
        pfslot_lose(k); /* the walk ends where it is */
        if (!pfbody_release_slot(k)) {
            pdeath_why = pfbody_why;
            return 0;
        } /* none while it walks (parked); for the order */
        if (!pslot_release(k)) {
            pdeath_why = pslot_why;
            return 0;
        } /* the seat's pointers back */
        pvehk_equip(k, suit); /* its weapon groups, as X4's eject restores them */
        if (!thrown) { /* thrown out: no ship to start from, it stays where MD put it */
            (void)pvehk_launch(k, suit, left_ship); /* X4's exit pose and push from the ship left */
        }
        if (!pvehk_seat(k, d->suit, "suited")) {
            return 0;
        }
        if (!thrown) {
            hwp_player_left(left_ship); /* on a highway: its traffic's now; the suit started there */
        }
        pvehk_watch_start(k, suit, tick);
        pvehk_changed(k, left_object, left_room); /* MD: its player changed object and room */
        pvehk_control(k, 1); /* ...and took the suit's controls */
        d->home = home;
        d->out = 2;
        d->ask = d->ranged = 0;
        d->dock_tick = 0;
        d->arrive = 0;
        d->arrive_room = NULL;
        ++pvehk_outs;
        return 1;
    }
    /* In its suit: home once X4 asked to put its player into the ship it left or the suit is under it; aboard
     * another ship once X4 asked for it. With the board's way (pilot_teleport.h) X4's move is the board's. */
    if (ptele_board_on()) {
        d->arrive = 0;
        d->arrive_room = NULL;
        return ptele_board(k);
    }
    unsigned char *home = d->home ? pdeath_find(pdeath_map, d->home, 4) : NULL, *parent = NULL,
                  *suit = x->ship, *aboard = NULL;
    void **vtable = NULL;
    double now = 0;
    int arrived = 0;
    uint64_t to = d->home;
    if (d->arrive) {
        /* without a room X4 names the ship the suit docked at: home only where the suit is under it */
        unsigned char *room = d->arrive_room;
        d->arrive = 0;
        d->arrive_room = NULL;
        arrived = home && room && uics_under(room, home);
        if (!arrived && x->seated && (aboard = pvehk_aboard(k, room, home))) {
            (void)read_local(aboard + 8, &to, 8);
        } else if (!arrived && room) {
            InterlockedIncrement64(&pvehk_enters_else);
        }
    }
    if (aboard) {
        if (!x->seated || !suit) {
            return 1;
        }
    } else if (!home || !x->seated || !suit || !read_local(suit + 0x70, &parent, 8) ||
               !(arrived || uics_under(parent, home))) {
        return 1;
    }
    /* The body off the suit first: a suit has a cockpit room, and its kill below would take P_k with it. */
    uint64_t left_object = 0, left_room = 0;
    unsigned left_class = 0x79u;
    pvehk_where(k, &left_object, &left_room);
    {
        uint64_t id = 0;
        pvehk_control_of(suit, &id, &left_class);
    }
    if (!pfbody_release_slot(k)) {
        pdeath_why = pfbody_why;
        return 0;
    }
    if (!pslot_release(k)) {
        pdeath_why = pslot_why;
        return 0;
    }
    if (pnat_fn.time(&now) && read_local(suit, &vtable, 8) && vtable) {
        ((hitn_kill_fn)vtable[PDEATH_KILL_SLOT])(suit, PDEATH_KILL_REMOVED, NULL, now);
    }
    {
        const int untaken =
                pfslot_armed &&
                pfslot_ship_docked(aboard ? aboard : home); /* a docked or stored ship: the docked seat */
        pslot_seat_untaken = untaken;
        const int seated = pvehk_seat(k, to, aboard ? "aboard" : "home");
        pslot_seat_untaken = 0;
        if (!seated) {
            return 0;
        }
    }
    pvehk_changed(k, left_object, left_room);
    pvehk_control_id(k, 0, left_object, left_class);
    pvehk_control(k, 1); /* off the suit's controls, at its ship's (the arrival is the seat) */
    d->out = 0;
    d->home = 0;
    d->suit = 0;
    d->ask = d->ranged = 0;
    d->dock_tick = 0;
    d->arrive = 0;
    d->arrive_room = NULL;
    if (aboard) {
        InterlockedIncrement64(&pvehk_aboards);
    } else {
        ++pvehk_homes;
    }
    return 1;
}
#endif
/* X4 took slot k's player out of its suit into the ship it left: after a dock key, P_k alive, its parent
 * chain at that ship and not at the suit. Asked before the death test: the suit X4 removes after the take is
 * no death. 1 handled (home), 0 not this, -1 failed. */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static uint64_t pvehk_taken_in;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (airlock_pass.rs) */
static int pvehk_taken(unsigned k, uint64_t tick) {
    pslot_slot *x = &pslots[k];
    pilot_slot *s = &pilot_slots[k - 1];
    pdeath_slot *d = &pdeath_slots[k - 1];
    unsigned char *inside = NULL, *suit = x->ship, life = 1, lifecycle = 1;
    void **vtable = NULL;
    double now = 0;
    if (d->out != 2 || s->dead || d->lost || !d->dock_tick || tick > d->dock_tick + PVEHK_DOCK_WINDOW ||
        !x->seated || !suit || !x->player) {
        return 0;
    }
    unsigned char *home = d->home ? pdeath_find(pdeath_map, d->home, 4) : NULL;
    if (!home || home == suit || !read_local(x->player + PDEATH_LIFECYCLE, &life, 1) || life) {
        return 0;
    }
    if (!read_local(x->player + 0x70, &inside, 8) || !inside || uics_under(inside, suit) ||
        !uics_under(inside, home)) {
        return 0;
    }
    uint64_t left_object = 0, left_room = 0;
    unsigned left_class = 0x79u;
    pvehk_where(k, &left_object, &left_room);
    {
        uint64_t id = 0;
        pvehk_control_of(suit, &id, &left_class);
    }
    if (!pfbody_release_slot(k)) {
        pdeath_why = pfbody_why;
        return -1;
    }
    if (read_local(suit + PDEATH_LIFECYCLE, &lifecycle, 1) && !lifecycle &&
        pslot_controller_has(suit, 0, x->controller) == 1) {
        if (!pslot_release(k)) {
            pdeath_why = pslot_why;
            return -1;
        }
        if (pnat_fn.time(&now) && read_local(suit, &vtable, 8) && vtable) {
            ((hitn_kill_fn)vtable[PDEATH_KILL_SLOT])(suit, PDEATH_KILL_REMOVED, NULL, now);
        }
    } else {
        pslot_retire(k);
    }
    if (!pvehk_seat(k, d->home, "home")) {
        return -1;
    }
    pvehk_changed(k, left_object, left_room);
    pvehk_control_id(k, 0, left_object, left_class);
    pvehk_control(k, 1);
    d->out = 0;
    d->home = 0;
    d->suit = 0;
    d->ask = d->ranged = 0;
    d->dock_tick = 0;
    ++pvehk_homes;
    ++pvehk_taken_in;
    return 1;
}
#endif
