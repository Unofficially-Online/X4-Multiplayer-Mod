/* Pilot foot, part: K1: every live pass. */

/* ---- K1: every live pass ---- */

/* Only a recent local UI report may clear the menu guard. */
static int pfoot_menus_clear(void) {
    return pfoot_lua_menus == 0 && stats.issued >= pfoot_lua_menus_tick &&
           stats.issued - pfoot_lua_menus_tick <= PFOOT_MENUS_FRESH;
}

/* Detect a stale hold only while walking without a local conversation or open menu. */
static int pfoot_stale_check(int first, int walks, int own_talk, uint32_t was, uint32_t left, int seat,
                             int talk) {
    const unsigned requested = pfoot_request_byte();
    const int due = pfoot_unstuck_due && walks && !own_talk;
    int stale = 0;
    if (walks && !own_talk && left && (due || pfoot_menus_clear()) && (!first || !requested)) {
        if (due || ++pfoot_stale_run >= PFOOT_STALE_PASSES) {
            stale = 1;
        }
    } else {
        pfoot_stale_run = 0;
    }
    pfoot_unstuck_due = 0;
    if (stale && !pfoot_stale_on) {
        pfoot_stale_note(1, was, left, seat, talk, requested, due);
        pfoot_stale_on = 1;
        InterlockedIncrement64(&pfoot_stale_episodes);
    } else if (!stale && pfoot_stale_on && !pfoot_stale_run) {
        pfoot_stale_note(0, was, left, seat, talk, requested, due);
        pfoot_stale_on = 0;
    }
    if (stale) {
        InterlockedIncrement64(&pfoot_stale_passes);
    }
    return stale;
}

/* Another player's talk asks X4 for the walking keys anew on every pass. Holds already found to be nobody's do not
 * take them away then; one hold more, a menu or this client's own talk still does. */
static int pfoot_stale_keep(int walks, int talk, uint32_t left, int found) {
    if (!walks || left < pfoot_stale_left) {
        pfoot_stale_left = 0;
    }
    if (found) {
        pfoot_stale_left = left;
        return 0;
    }
    if (!talk || !left || left > pfoot_stale_left || !pfoot_menus_clear()) {
        return 0;
    }
    InterlockedIncrement64(&pfoot_stale_kept);
    return 1;
}

/* Whether X4's count holds one for player 1's seat. X4 adds it for the pilot's seat alone (0x716670 -> 0x70dc50), none
 * for a gunner's post, a passenger chair or the captain's quarters. So the pilot's seat has it until the count is seen
 * at nothing while they sit, and another seat has it only once a hold was left over with no menu open (a game saved at
 * a post). Taken off without it, the hold of this client's own map went: walking keys under it, and no cursor. */
enum { PFOOT_SEAT_NONE, PFOOT_SEAT_PILOT, PFOOT_SEAT_OTHER };
static int pfoot_seat_held(int first, int walks, uint32_t was) {
    int seat = PFOOT_SEAT_NONE;
    if (!first && pfslot_canon_seated()) {
        seat = pfoot_in_pilot_seat(pfoot_post_player()) ? PFOOT_SEAT_PILOT : PFOOT_SEAT_OTHER;
    }
    if (seat != pfoot_seat_kind) {
        pfoot_seat_kind = seat;
        pfoot_seat_in = seat == PFOOT_SEAT_PILOT;
    }
    if (!was) {
        pfoot_seat_in = 0;
    }
    if (walks && seat && was && !pfoot_seat_in) {
        InterlockedIncrement64(&pfoot_seat_bare);
    }
    return walks && pfoot_seat_in;
}

/* Lend the local count to the refresh only, then restore all holds. X4's first-person count holds one for
 * the canonical player in the pilot's seat: while this client's own slot walks and the canonical player sits
 * there, the refresh sees the count without that one. */
static void pfoot_k1_walk(void) {
    if (!pfoot_fp_refresh) {
        return;
    }
    const int first = pstk_capture_slot < 2;
    const char walks = (char)(first ? pfoot_armed && pfoot_state == PFOOT_WALKING && !pfoot_in_chair() &&
                                              !cvo_own_choices(1)
                                    : pfoot_walk_controls());
    volatile uint32_t *count = (volatile uint32_t *)X4B(pnat_base, PFOOT_COUNTER);
    const uint32_t was = *count;
    const int seat = pfoot_seat_held(first, walks, was);
    const int talk = walks && was > (unsigned)seat && cvo_other_speaking(pstk_capture_slot);
    const uint32_t left = was - (unsigned)seat - (unsigned)talk;
    const int own_talk = walks && left && cvo_own_speaking(pstk_capture_slot);
    const int stale = pfoot_stale_check(first, walks, own_talk, was, left, seat, talk);
    const int found = stale && pfoot_stale_run >= PFOOT_STALE_PASSES;
    const int recover = pfoot_stale_keep(walks, talk, left, found) || stale;
    const int unrequested = first && walks && !was && !pfoot_request_byte();
    if (found && pfoot_seat_kind) {
        pfoot_seat_in = 1; /* nobody's menu: their seat's after all */
    }
    if (first && !talk && !recover && !unrequested) {
        return;
    }
    if (seat) {
        InterlockedIncrement64(&pfoot_k1_unseated);
    }
    if (seat || talk || recover) {
        *count = recover ? 0u : left;
    }
    pfoot_fp_refresh(walks);
    if (seat || talk || recover) {
        *count = was;
    }
}

/* This client's contexts, keys and UI as its own slot wants them. */
static void pfoot_k1_reconcile(void) {
    if (!pfoot_k1() || !pnat_base) {
        return;
    }
    unsigned char flight = *(volatile unsigned char *)(X4B(
                          pnat_base, X4_RVA_PLAYER_CONTROLLER_INPUT_CONTEXTS_REQUESTED)),
                  walking = pfoot_request_byte();
    const int own = pfoot_own_seated();
    volatile unsigned char *enabled = (volatile unsigned char *)(X4B(pnat_base, PFOOT_CONTROLS_ENABLED));
    /* An open edge this client's own slot made true meanwhile: its own now, recorded. */
    if (pfoot_k1_held > 0 && !own) {
        (void)pstk_record_event(PSTK_SPACE, 8, 0u);
        pfoot_k1_held = 0;
    } else if (pfoot_k1_held < 0 && pfoot_own_flies()) {
        (void)pstk_record_event(PSTK_SPACE, 8, 1u);
        pfoot_k1_held = 0;
    }
    /* The controls' enabled byte as this client's own slot has it, before X4's refresh reads it. Slot 1
     * seated with X4's own PlayerController has it set, only while this window is active (cursor capture). */
    const int canon = pstk_capture_slot < 2 && own && pfoot_state == PFOOT_SEATED && pnat_fn.controller &&
                      pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)) == (void *)pnat_controller &&
                      pstk_focused();
    if (own && !*enabled && (pfoot_k1_held > 0 || pstk_capture_slot >= 2 || canon)) {
        *enabled = 1;
        InterlockedIncrement64(&pfoot_k1_enabled);
    } else if (!own && *enabled && pfoot_k1_held < 0 &&
               !(pstk_capture_slot < 2 && pfoot_seated_off_controls())) {
        *enabled = 0;
        InterlockedIncrement64(&pfoot_k1_enabled);
    }
    /* X4's "contexts requested" byte turned against an open edge, so that X4's refresh acts. */
    {
        volatile unsigned char *requested =
                (volatile unsigned char *)(X4B(pnat_base, X4_RVA_PLAYER_CONTROLLER_INPUT_CONTEXTS_REQUESTED));
        if (pfoot_k1_held > 0 && own && *requested) {
            *requested = 0;
            InterlockedIncrement64(&pfoot_k1_turned);
        } else if (pfoot_k1_held < 0 && !pfoot_own_flies() && !*requested) {
            *requested = 1;
            InterlockedIncrement64(&pfoot_k1_turned);
        }
    }
    { /* a client of slot 2..N: the refresh counts without the canonical player's eject (pfoot_canon_lock) */
        volatile uint32_t *share = (volatile uint32_t *)(X4B(pnat_base, 0x2f4b7e4u));
        const uint32_t was = *share;
        const int lock = pstk_capture_slot >= 2 && was && pfoot_canon_lock();
        if (lock) {
            *share = was - 1u;
            InterlockedIncrement64(&pfoot_k1_unlocked);
        }
        pnat_fn.refresh((char)own);
        if (lock) {
            *share = was;
        }
    }
    pfoot_k1_manager(); /* every client: the UI's manager follows this process's own player */
    pfoot_k1_undock(); /* every client: the UNDOCK key's context by this client's own player */
    pfoot_k1_walk();
    if (pstk_capture_slot < 2) {
        if (*(volatile unsigned char *)(X4B(pnat_base, X4_RVA_PLAYER_CONTROLLER_INPUT_CONTEXTS_REQUESTED)) !=
            flight) {
            InterlockedIncrement64(&pfoot_k1_fixed);
        }
        pfoot_k1_getup(); /* ...the GET_UP key's context after another slot's edge (pfoot_k1_getup) */
        pfoot_k1_ui(); /* ...the UI's half is put right after another slot's edge (pfoot_k1_ui) */
        pres_plan_canon(); /* ...and its game plan (players/slots/pilot_present.h) */
        return;
    }
    if (*(volatile unsigned char *)(X4B(pnat_base, X4_RVA_PLAYER_CONTROLLER_INPUT_CONTEXTS_REQUESTED)) !=
                flight ||
        pfoot_request_byte() != walking) {
        InterlockedIncrement64(&pfoot_k1_fixed);
    }
    pfoot_k1_getup();
    pfoot_k1_ui();
}
