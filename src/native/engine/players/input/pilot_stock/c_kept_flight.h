/* Pilot stock, part: the options of X4's menu that change how a ship flies, each player's own.
 * X4 keeps one byte of each on every PC and asks it wherever a player's ship is flown. The player's own PC puts
 * its choice into every record; each step every client takes every slot's choice from that slot's record. While
 * the simulation runs, X4's byte is slot 1's choice (X4's player is slot 1's), inside slot k's scope slot k's:
 * what X4 asks of its player answers for the player whose ship it is, the same on every client. While X4's UI
 * runs it is this PC's own again, so the options menu and the HUD show it and a change there is taken over.
 * With pstk_own_options (the session default), else every option is the session's (settings.h).
 * C in both builds. History: docs/native/history/pilot_stock.md */

/* ---- X4's bytes ---- */

/* Each option's byte, its bit in a record, and what the byte says without the bit. */
static const struct {
    unsigned rva;
    unsigned char bit, plain;
} pstk_fly_options[] = {{X4_RVA_OPTIONS_OPTION_AUTOROLL, PSTK_FLY_NO_ROLL, 1},
                        {X4_RVA_OPTIONS_OPTION_COLLISION_ASSIST, PSTK_FLY_NO_AVOID, 1},
                        {X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST, PSTK_FLY_BOOST_TOGGLE, 0},
                        {X4_RVA_OPTIONS_OPTION_STOP_SHIP_IN_MENUS, PSTK_FLY_MENU_STOPS, 0}};
static unsigned char pstk_fly_read(void) {
    unsigned char fly = 0;
    for (unsigned i = 0; i < PSTK_COUNT(pstk_fly_options); i++) {
        const unsigned char now = *(volatile unsigned char *)X4B(pnat_base, pstk_fly_options[i].rva) != 0;
        fly |= now != pstk_fly_options[i].plain ? pstk_fly_options[i].bit : 0u;
    }
    return fly;
}
static void pstk_fly_place(unsigned char fly) {
    pstk_fly_placed = fly;
    for (unsigned i = 0; i < PSTK_COUNT(pstk_fly_options); i++) {
        *(volatile unsigned char *)X4B(pnat_base, pstk_fly_options[i].rva) =
                pstk_fly_options[i].plain ^ ((fly & pstk_fly_options[i].bit) != 0);
    }
}
static int pstk_fly_on(void) {
    return pstk_own_options && pstk_fly_known;
}
/* What stands there is not what was placed: the player turned it, by X4's menu or its key. */
static void pstk_fly_take(void) {
    const unsigned char turned = pstk_fly_read() ^ pstk_fly_placed;
    if (turned) {
        pstk_fly_own ^= turned;
        InterlockedIncrement64(&pstk_fly_turned);
    }
}

/* ---- The step ---- */

/* Every pass of a session, before the records: this PC's own choice read the first time (X4 took it from its
 * settings), later taken when it changed; from here on slot 1's. */
static void pstk_fly_step(void) {
    if (!pstk_own_options || pstk_fly_ended) {
        return;
    }
    if (!pstk_fly_known) {
        pstk_fly_own = pstk_fly_read();
        pstk_fly_known = 1;
    } else {
        pstk_fly_take();
    }
    pstk_fly_place(pstk_fly_slots[0]);
}
/* This step's record of a slot is the first to say that a menu stops its ship (c_kept_space.h); it had one
 * before. */
static unsigned char pstk_fly_stops[PILOT_SLOTS], pstk_fly_had[PILOT_SLOTS];
/* Slot `slot`'s record of this step; r NULL: it has none (absent, dropped), X4's defaults then. */
static void pstk_fly_replay(unsigned slot, const pstk_record *r) {
    const unsigned char fly = pstk_own_options && r ? r->fly : 0u;
    pstk_fly_stops[slot - 1] =
            pstk_fly_had[slot - 1] && (fly & ~pstk_fly_slots[slot - 1] & PSTK_FLY_MENU_STOPS) != 0;
    pstk_fly_had[slot - 1] = r != NULL;
    if (pstk_fly_slots[slot - 1] != fly) {
        pstk_fly_slots[slot - 1] = fly;
        InterlockedIncrement64(&pstk_fly_told);
    }
    if (slot == 1 && pstk_fly_on()) {
        pstk_fly_place(fly);
    }
}
/* Into slot k's scope and out of it (players/slots/pilot_slots.h). */
static void pstk_fly_enter(unsigned k) {
    if (pstk_fly_on()) {
        pstk_fly_place(pstk_fly_slots[k - 1]);
    }
}
static void pstk_fly_leave(void) {
    if (pstk_fly_on()) {
        pstk_fly_place(pstk_fly_slots[0]);
    }
}
/* Whether slot's ship rolls upright by itself: its player's option (the pathing pass asks, by pilot_travel). */
static int pstk_fly_rolls(unsigned slot) {
    return !(pstk_fly_slots[slot - 1] & PSTK_FLY_NO_ROLL);
}

/* ---- This PC's own ---- */

/* Whether this PC's player has "Boost Toggle" on: the look ahead for the own ship asks (own_throttle), at any
 * moment of a frame, so not X4's byte while it is slot 1's. */
static int pstk_fly_toggles(void) {
    unsigned char on = 0;
    if (pstk_fly_on()) {
        return (pstk_fly_own & PSTK_FLY_BOOST_TOGGLE) != 0;
    }
    return pnat_base && read_local(X4B(pnat_base, X4_RVA_OPTIONS_OPTION_TOGGLE_BOOST), &on, 1) && on;
}

/* X4's UI is about to run: this PC's own choice for its menu and HUD. A pathing pass still running reads
 * slot 1's. */
static void pstk_fly_show(void) {
    if (!pstk_fly_on() || pstk_fly_placed == pstk_fly_own) {
        return;
    }
    x4ppath_scope_begins();
    pstk_fly_place(pstk_fly_own);
}
/* It has run. */
static void pstk_fly_shown(void) {
    if (pstk_fly_on()) {
        pstk_fly_take();
        pstk_fly_place(pstk_fly_slots[0]);
    }
}
/* The session's stop: X4's bytes are this PC's own again. */
static void pstk_fly_stop(void) {
    if (pstk_fly_known) {
        pstk_fly_take();
        pstk_fly_place(pstk_fly_own);
    }
    pstk_fly_known = 0;
    pstk_fly_ended = 1;
}
/* Its start, before the first step (a load in the running game may not have stopped the last one). */
static void pstk_fly_start(void) {
    pstk_fly_stop();
    memset(pstk_fly_slots, 0, sizeof(pstk_fly_slots));
    /* no slot had a record yet, on this PC as on one that has only now started its X4 */
    memset(pstk_fly_stops, 0, sizeof(pstk_fly_stops));
    memset(pstk_fly_had, 0, sizeof(pstk_fly_had));
    pstk_fly_ended = 0;
    pstk_fly_own = pstk_fly_placed = 0;
    pstk_fly_turned = pstk_fly_told = 0;
}

/* ---- The status row ---- */

/* fly=OWN/SLOT 1.SLOT 2..../turned/told, the options as PSTK_FLY_* bits; its length, 0 without room. */
static int pstk_fly_status(char *out, size_t capacity) {
    char slots[2 * PILOT_SLOTS + 1];
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        slots[2 * i] = "0123456789abcdef"[pstk_fly_slots[i] & 15u];
        slots[2 * i + 1] = i + 1 < PILOT_SLOTS ? '.' : 0;
    }
    const int n = snprintf(out, capacity, " fly=%u/%s/%lld/%lld", pstk_fly_own, slots,
                           (long long)pstk_fly_turned, (long long)pstk_fly_told);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
