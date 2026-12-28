/* Pilot death, part: slot 1's vehicle changes that are no death (the airlock, the way back into a ship). */

/* ---- Slot 1 into a suit ---- */

/* X4's own player leaves through an airlock into a suit: a PlayerController on another ship than slot 1's.
 * With an applied airlock or control action behind it (pveh_allow, a window of PVEH_WINDOW ticks) the pass
 * adopts the suit as slot 1's ship, as a respawn adopts a new ship. Events suit1, seat1.
 * A ship shot down around X4's player on foot throws them into a suit without any action before it
 * (pveh_thrown, event thrown), also when it is another player's and slot 1's own is whole (315e78).
 * Status: vehicle=adopts/lefts/in suit/aboards. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEH_WINDOW 1800u
#define PVEH_SUIT_VTABLE 0x2b789b0u /* U::SpaceSuit */
#endif
/* pveh_in_suit is players/input/pilot_native.h's (the stop's text). */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static uint64_t pveh_allow_until, pveh_adopts, pveh_lefts;
static const char *pveh_why = "-";
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (vehicle1.rs) */
static void pveh_allow(uint64_t tick) {
    pveh_allow_until = tick + PVEH_WINDOW;
}
/* Another ship than slot 1's holds X4's player: expected when the slot has no ship, or inside the window of
 * an applied action. */
static int pveh_adopt_ok(uint64_t tick, const unsigned char *ship_now) {
    if (!pdeath_armed) {
        return 0;
    }
    return !ship_now || (pveh_allow_until && tick <= pveh_allow_until);
}
static int pveh_is_suit(const unsigned char *ship) {
    void *vtable = NULL;
    return read_local(ship, &vtable, 8) && pnat_base && vtable == (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE));
}
/* A living spacesuit X4's player controls is theirs, whatever they flew before. */
static int pveh_thrown(const unsigned char *ship) {
    unsigned char life = 1;
    if (!pdeath_armed || !ship || !read_local(ship + PDEATH_LIFECYCLE, &life, 1) || life ||
        !pveh_is_suit(ship)) {
        return 0;
    }
    pdeath_event("thrown", 1);
    return 1;
}
static void pvehk_watch_start(unsigned k, unsigned char *suit, uint64_t tick); /* suit_launch.h */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (vehicle1.rs) */
static int pveh_adopt(uint64_t tick, unsigned char *controller) {
    pilot_slot *s = &pilot_slots[0];
    pdeath_slot *d = &pdeath_slots[0];
    unsigned char *ship = NULL;
    uint64_t id = 0;
    if (!controller || !read_local(controller + 0x28, &ship, 8) || !ship || !read_local(ship + 8, &id, 8) ||
        !id) {
        pveh_why = "vehicle_controller";
        return 0;
    }
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[0], 1);
        memset(&pfire_slots[0], 0, sizeof(pfire_slots[0]));
    }
    s->runtime = id;
    s->reversed = 1;
    s->renewed = 1;
    s->dead = 0;
    s->seen = 0;
    if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player) || s->object != ship) {
        pveh_why = "vehicle_unresolved";
        return 0;
    }
    pnat_controller = controller;
    pnat_ship = ship;
    d->lost = 0;
    d->state = PDEATH_ALIVE;
    pveh_in_suit = pveh_is_suit(ship);
    pveh_allow_until = 0;
    ++pveh_adopts;
    pdeath_event(pveh_in_suit ? "suit1" : "seat1", 1);
    if (pveh_in_suit) {
        pvehk_watch_start(1, ship, tick);
    }
    return 1;
}
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* Another player's slot (2..N) holds ship as its controlled or seated ship; not one they gave away. */
static int pveh_other_slot_ship(const unsigned char *ship) {
    for (unsigned j = 2; j <= pilot_slot_count && j <= PILOT_SLOTS; j++) {
        if (((pilot_slots[j - 1].resolved && pilot_slots[j - 1].object == ship) ||
             (pslots[j].seated && pslots[j].ship == ship)) &&
            !uitrade_ship_given(j, ship)) {
            return 1;
        }
    }
    return 0;
}
/* A container ancestor (U::Container, class 0x6f) above ship: docked on a pad or stored inside a
 * station or carrier rather than flying free in a zone. */
static int pveh_ship_inside(const unsigned char *ship) {
    unsigned char *c = (unsigned char *)ship;
    for (unsigned depth = 0; c && depth < 16; depth++) {
        void **vtable = NULL;
        unsigned char is = 0;
        int fault = 0;
        if (!read_local(c + 0x70, &c, 8) || !c || !read_local(c, &vtable, 8) || !vtable) {
            return 0;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vtable[0x11e8u / 8u])(c, 0x6f);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return 0;
        }
        if (is) {
            return 1;
        }
    }
    return 0;
}
/* Slot 1 sat down in the pilot's seat of another docked ship (no PlayerController yet): adopt that ship
 * immediately so PFOOT_DOCKED tracks it, Get Up works, SAVE_SLOT saves it, and undocking hours later sees
 * ship == pnat_ship_now without relying on a bounded pveh_allow_until window. */
static int pveh_adopt_docked(unsigned char *ship) {
    pilot_slot *s = &pilot_slots[0];
    pdeath_slot *d = &pdeath_slots[0];
    unsigned char life = 1;
    uint64_t id = 0;
    if (!pdeath_armed || s->dead || pveh_in_suit || !ship || !read_local(ship + 8, &id, 8) || !id ||
        !read_local(ship + PDEATH_LIFECYCLE, &life, 1) || life) {
        return 0;
    }
    if (pveh_is_suit(ship)) {
        return 0;
    }
    if (pveh_other_slot_ship(ship)) {
        return 0;
    }
    const uint64_t was = s->runtime;
    s->runtime = id;
    s->reversed = 1;
    s->renewed = 1;
    s->seen = 0;
    if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player) || s->object != ship) {
        s->runtime = was;
        s->seen = 0;
        return 0;
    }
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[0], 1);
        memset(&pfire_slots[0], 0, sizeof(pfire_slots[0]));
    }
    pnat_ship = ship;
    pnat_controller = NULL;
    d->lost = 0;
    d->state = PDEATH_ALIVE;
    pveh_in_suit = 0;
    pveh_allow_until = 0;
    ++pveh_adopts;
    pdeath_event("seat1", 1);
    return 1;
}
#endif

/* ---- Slot 1 out of its suit ---- */

/* The suit gone or left while X4's player lives: X4 teleported it into a ship. The life asked is the Player
 * entity's, not the controller's object, which is none exactly then. (pveh_player_test lives in c_shared.h.) */
/* X4's entry from a docked suit stands the player in the ship the suit docked at: that ship is slot 1's from
 * there on, as after a stand-up. It is the player's first ancestor of the ship class, asked again every pass
 * for PVEH_WINDOW ticks after the suit was left. Events left1, aboard1. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEH_SHIP_CLASS 0x70
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static uint64_t pveh_aboards, pveh_aboard_until;
#endif
/* tests: in place of the walk up the parents */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static unsigned char *(*pveh_around_test)(const unsigned char *);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (vehicle1.rs) */
static unsigned char *pveh_ship_from(unsigned char *c);
static unsigned char *pveh_ship_around(const unsigned char *player) {
    unsigned char *c = NULL;
    if (pveh_around_test) {
        return pveh_around_test(player);
    }
    if (!player || !read_local(player + 0x70, &c, 8)) {
        return NULL;
    }
    return pveh_ship_from(c);
}
/* c or its first ancestor of the ship class. */
static unsigned char *pveh_ship_from(unsigned char *c) {
    for (unsigned depth = 0; c && depth < 32; depth++) {
        void **vtable = NULL;
        unsigned char is = 0;
        int fault = 0;
        if (!read_local(c, &vtable, 8) || !vtable) {
            return NULL;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vtable[0x11e8u / 8u])(c, PVEH_SHIP_CLASS);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return NULL;
        }
        if (is) {
            return c;
        }
        if (!read_local(c + 0x70, &c, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static int pveh_aboard(pilot_slot *s, pdeath_slot *d) {
    const unsigned char *player = pveh_player_test ? pveh_player_test : pslot_p1 ? pslot_p1 : pnat_player();
    unsigned char life = 1, *ship;
    uint64_t id = 0;
    if (!d->lost || s->dead || pveh_in_suit || !player || !read_local(player + PDEATH_LIFECYCLE, &life, 1) ||
        life) {
        return 0;
    }
    if (!(ship = pveh_ship_around(player)) || !read_local(ship + 8, &id, 8) || !id ||
        !read_local(ship + PDEATH_LIFECYCLE, &life, 1) || life) {
        return 0;
    }
    if (pveh_is_suit(ship)) {
        return 0;
    }
    const uint64_t was = s->runtime;
    s->runtime = id;
    s->reversed = 1;
    s->renewed = 1;
    s->seen = 0;
    if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player) || s->object != ship) {
        s->runtime = was;
        s->seen = 0;
        return 0;
    } /* stays without a ship */
    pnat_ship = ship;
    pnat_controller = NULL;
    d->lost = 0;
    d->state = PDEATH_ALIVE;
    ++pveh_aboards;
    pveh_aboard_until = 0;
    pdeath_event("aboard1", 1);
    return 1;
}
static int pveh_left(pilot_slot *s, pdeath_slot *d, uint64_t tick, const unsigned char *controller) {
    unsigned char life = 1;
    if (!pveh_in_suit || s->dead || d->lost || (controller && !pdeath_dying(s))) {
        return 0;
    }
    const unsigned char *player = pveh_player_test ? pveh_player_test : pslot_p1 ? pslot_p1 : pnat_player();
    if (!player || !read_local(player + PDEATH_LIFECYCLE, &life, 1) || life) {
        return 0; /* the player goes too: a death */
    }
    pveh_in_suit = 0;
    ++pveh_lefts;
    if (pfire_armed) {
        (void)pfire_end(s, &pfire_slots[0], 1);
        memset(&pfire_slots[0], 0, sizeof(pfire_slots[0]));
    }
    d->lost = 1;
    d->ship = 0; /* no ship until X4 seats its player again (pveh_adopt_ok: any seat) */
    pnat_ship = NULL;
    pnat_controller = NULL;
    if (pfoot_armed) {
        pfoot_state = PFOOT_WALKING;
        pfoot_transition_tick = tick;
    }
    pdeath_event("left1", 1);
    pveh_aboard_until = tick + PVEH_WINDOW;
    (void)pveh_aboard(s, d);
    return 1;
}
#endif
