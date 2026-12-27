/* Pilot death, part: X4's entry of a suited player into a ship, for slots 2..N, and X4's entry check that
 * waits on X4's own player's flight control. */

/* ---- X4's suited entry ---- */

/* X4's entry (0x710390) moves its suited player into a ship: for a slot's player the seat would still point
 * at the suit's deleted controller. Both call sites are re-pointed here. With the board's way
 * (pilot_teleport.h) X4's entry runs in slot k's scope; else the call is noted and the pass seats the slot.
 * A slot whose left ship is not known (behind every load) or gone boards as every other: the board stands it
 * in the room without a ship. Another slot's ship is no way in.
 * Status: enter=installed/noted/elsewhere/aboard/x4/no_home/unscoped/others (no_home: of x4, those without a
 * known ship). */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_ENTER 0x710390u
#define PVEHK_ENTER_SIZE 0xf7u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_ENTER_SHA "09b162991c875b59a604b1f4265d485a37d4eb8783ee1caf469cab801b731843"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_ENTER_SITE_KEY 0x7313e6u
#define PVEHK_ENTER_SITE_FRAME 0x7315d5u
#define PVEHK_ENTER_STUB 0x100u /* on the slots' near page, after the lookup's (0xe0) */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
typedef void (*pvehk_enter_fn)(void *player, void *suit, void *room, void *fourth, unsigned char fifth);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_enter_installed;
static unsigned char pvehk_enter_patched[2][5];
#endif
/* The board's way: players/slots/pilot_teleport.h. */
#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls them before their owner */
static int ptele_board_on(void);
static int ptele_board(unsigned k); /* players/slots/pilot_teleport.h */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static unsigned char *pveh_ship_from(unsigned char *c); /* vehicle1.h */
static int pvehk_others_ship(unsigned k, unsigned char *ship); /* airlock.h */
static volatile LONG64 pvehk_enters, pvehk_enters_else, pvehk_enters_x4, pvehk_board_no_home,
        pvehk_enters_unscoped, pvehk_aboards, pvehk_board_others;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static pvehk_enter_fn pvehk_enter_original; /* tests: in place of 0x710390 */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_entry.rs) */
/* The ship slot k left through its airlock, alive (players/slots/pilot_teleport.h, the board: its seat). */
static unsigned char *pvehk_home_ship(unsigned k) {
    const pdeath_slot *d = k >= 2 && k <= PILOT_SLOTS ? &pdeath_slots[k - 1] : NULL;
    unsigned char *home = NULL, life = 1;
    if (!d || !d->home || !pdeath_find || !(home = pdeath_find(pdeath_map, d->home, 4)) ||
        !read_local(home + PDEATH_LIFECYCLE, &life, 1) || life) {
        return NULL;
    }
    return home;
}
#endif
/* Where X4's entry puts the player when it names no room: from the component on the suit's connection 14
 * (X4's own lookup 0x4a76a0, pinned at the install), its first ancestor of class 0x6f; NULL when
 * unreadable. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_CONNECTIONS 0xc0u
#define PVEHK_CONNECTION_SLOT 0xeu
#define PVEHK_CONNECTION_FIND 0x4a76a0u
#define PVEHK_CONNECTION_FIND_SIZE 295u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_CONNECTION_FIND_SHA "4d01bfc7c99eaaccf9be672ddaad51a275a940258a37c6cb20033d98910357fa"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_CONNECTION_FLAGS 0x391be0eu /* the byte X4 passes */
#define PVEHK_CONNECTION_FILTER 0x31bc518u /* the filter object X4 passes */
#define PVEHK_ENTRY_CLASS 0x6f
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
typedef void *(*pvehk_find_fn)(uint64_t *out, void *connections, unsigned slot, unsigned char flags,
                               void *filter);
static pvehk_find_fn pvehk_find; /* 0x4a76a0 once pinned; tests set their own */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_entry.rs) */
static unsigned char *pvehk_entry_target(unsigned char *suit) {
    uint64_t out[8] = {0};
    unsigned char *connections = NULL, *holder = NULL, *c = NULL, flags = 0;
    int fault = 0;
    if (!pvehk_find || !suit || !read_local(suit + PVEHK_CONNECTIONS, &connections, 8) || !connections ||
        !read_local(X4B(pnat_base, PVEHK_CONNECTION_FLAGS), &flags, 1)) {
        return NULL;
    }
    __try {
        pvehk_find(out, connections, PVEHK_CONNECTION_SLOT, flags, X4B(pnat_base, PVEHK_CONNECTION_FILTER));
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault || !out[0] || !out[1] || !read_local((unsigned char *)(uintptr_t)out[1] + 0x20, &holder, 8) ||
        !holder || !read_local(holder + 0x18, &c, 8) || !c || !read_local(c + 0x70, &c, 8)) {
        return NULL;
    }
    for (unsigned depth = 0; c && depth < 32; depth++) {
        void **vtable = NULL;
        unsigned char is = 0;
        if (!read_local(c, &vtable, 8) || !vtable) {
            return NULL;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vtable[0x11e8u / 8u])(c, PVEHK_ENTRY_CLASS);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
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
static void pvehk_enter(void *player, void *suit, void *room, void *fourth, unsigned char fifth) {
    const pvehk_enter_fn original =
            pvehk_enter_original ? pvehk_enter_original : (pvehk_enter_fn)(X4B(pnat_base, PVEHK_ENTER));
    for (unsigned k = 2; player && k <= PILOT_SLOTS; k++) {
        if (pslots[k].player != (unsigned char *)player) {
            continue;
        }
        pdeath_slot *d = &pdeath_slots[k - 1];
        InterlockedIncrement64(&pvehk_enters);
        if (!pdeath_armed || d->out != 2 || pilot_slots[k - 1].dead) {
            return; /* never X4's move for a slot's player otherwise */
        }
        if (ptele_board_on()) {
            const int homeless = !pvehk_home_ship(k);
            if (pvehk_others_ship(k, pveh_ship_from(room ? (unsigned char *)room
                                                         : pvehk_entry_target((unsigned char *)suit)))) {
                InterlockedIncrement64(&pvehk_board_others);
                return; /* another player's ship: no way in (counted), the suit stays */
            }
            const int own = pstk_scope_slot == k;
            if (!own && (pstk_scope_slot || !pslot_enter(k))) {
                InterlockedIncrement64(&pvehk_enters_unscoped);
                return;
            }
            int fault = 0;
            __try {
                original(player, suit, room, fourth, fifth);
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                fault = 1;
            }
            if (!own && !pslot_leave(k)) {
                (void)pdeath_fail(pslot_leave_named("enter_leave"));
            }
            if (fault) {
                (void)pdeath_fail("enter_fault");
            }
            if (homeless) {
                InterlockedIncrement64(&pvehk_board_no_home);
            }
            InterlockedIncrement64(&pvehk_enters_x4);
            return;
        }
        d->arrive_room = room ? (unsigned char *)room : pvehk_entry_target((unsigned char *)suit);
        d->arrive = 1; /* without the board's way: the pass seats the slot */
        return;
    }
    original(player, suit, room, fourth, fifth);
}
#endif

/* ---- X4's entry check while its own player has no flight control ---- */

/* U::Player's update asks whether a docked suit has arrived only behind X4's own player's flight byte. While
 * that byte is off, the pass asks X4's same three routines for every slot in its suit. Pinned; else nothing.
 * Status: poll=on/asked/entered. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_DOCKED 0x7ced40u /* (ship, &dock) */
#define PVEHK_DOCKED_SIZE 0x6du
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_DOCKED_SHA "0122c090f3b4047b9ade0772cf0e131d122b02794d89aef09c6d7e4ca5649fa2"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_ARRIVED 0x7d1c70u /* (ship) */
#define PVEHK_ARRIVED_SIZE 0x84u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_ARRIVED_SHA "af84c27d9efd9e487504a551eea3e57a3afb102e4c1b431c0f135133472efad5"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_DOCK_STEP 0x731560u /* (player) */
#define PVEHK_DOCK_STEP_HEAD 0x75u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_DOCK_STEP_SHA "33fcd7d1956a1bc1e9f66c6fc0c0f768a0cbcf4a44c52b28be018a97e3409477"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_DOCK_GATE 0x712160u /* 0x7113e0: the flight control byte, then the three */
#define PVEHK_DOCK_GATE_SIZE 0x86u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_DOCK_GATE_SHA "b7872ef6dff4fd3fecfe8e0a3e5bc9e0223ad031daa3bef72e7e5f66ccb96641"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_DOCK_STATE 0x368u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_poll_on;
static volatile LONG64 pvehk_polls, pvehk_poll_entered;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (suit_entry.rs) */
static void pvehk_poll_pins(void) {
    pvehk_poll_on = pnat_base && hash_ok(X4B(pnat_base, PVEHK_DOCKED), PVEHK_DOCKED_SIZE, PVEHK_DOCKED_SHA) &&
                    hash_ok(X4B(pnat_base, PVEHK_ARRIVED), PVEHK_ARRIVED_SIZE, PVEHK_ARRIVED_SHA) &&
                    hash_ok(X4B(pnat_base, PVEHK_DOCK_STEP), PVEHK_DOCK_STEP_HEAD, PVEHK_DOCK_STEP_SHA) &&
                    hash_ok(X4B(pnat_base, PVEHK_DOCK_GATE), PVEHK_DOCK_GATE_SIZE, PVEHK_DOCK_GATE_SHA);
}
static void pvehk_dock_poll(unsigned k) {
    pslot_slot *x = &pslots[k];
    unsigned char *dock = NULL;
    int state = 6, fault = 0;
    if (!pvehk_poll_on || !pvehk_enter_installed || !x->seated || !x->ship || !x->player ||
        *PNAT_U8(PNAT_FLIGHT)) {
        return;
    }
    InterlockedIncrement64(&pvehk_polls);
    __try {
        (void)((void *(*)(void *, void **))(void *)(X4B(pnat_base, PVEHK_DOCKED)))(x->ship, (void **)&dock);
        if (dock && read_local(dock + PVEHK_DOCK_STATE, &state, 4) && state != 6 &&
            ((unsigned char (*)(void *))(void *)(X4B(pnat_base, PVEHK_ARRIVED)))(x->ship)) {
            ((void (*)(void *))(void *)(X4B(pnat_base, PVEHK_DOCK_STEP)))(x->player);
            InterlockedIncrement64(&pvehk_poll_entered);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        pvehk_poll_on = 0;
    }
}

/* ---- Install and restore (with the guard) ---- */

/* Both call sites or neither; X4's connection lookup only where pinned. */
static void pvehk_enter_install(void) {
    if (pvehk_enter_installed || !pslot_page ||
        !hash_ok(X4B(pnat_base, PVEHK_ENTER), PVEHK_ENTER_SIZE, PVEHK_ENTER_SHA)) {
        return;
    }
    pvehk_find = hash_ok(X4B(pnat_base, PVEHK_CONNECTION_FIND), PVEHK_CONNECTION_FIND_SIZE,
                         PVEHK_CONNECTION_FIND_SHA)
                         ? (pvehk_find_fn)(void *)(X4B(pnat_base, PVEHK_CONNECTION_FIND))
                         : NULL;
    if (!pres_site_install(PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER, PVEHK_ENTER_STUB, (void *)pvehk_enter,
                           pvehk_enter_patched[0])) {
        return;
    }
    if (!pres_site_install(PVEHK_ENTER_SITE_KEY, PVEHK_ENTER, PVEHK_ENTER_STUB, (void *)pvehk_enter,
                           pvehk_enter_patched[1])) {
        (void)pres_site_uninstall(PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER, pvehk_enter_patched[0]);
        return;
    }
    pvehk_enter_installed = 1;
}
static void pvehk_enter_restore(void) {
    if (!pvehk_enter_installed) {
        return;
    }
    if (pres_site_uninstall(PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER, pvehk_enter_patched[0]) &&
        pres_site_uninstall(PVEHK_ENTER_SITE_KEY, PVEHK_ENTER, pvehk_enter_patched[1])) {
        pvehk_enter_installed = 0;
    }
}
#endif
