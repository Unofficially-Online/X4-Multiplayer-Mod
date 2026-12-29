/* The talk of a player who left the game is cancelled, at the step their rows end on every PC, and nobody
 * else's is (presentation/ui/replay/conversation_gone.h). */

static int tcgone_state_value, tcgone_calls, tcgone_forced, tcgone_allowed;
static unsigned char tcgone_manager[CGONE_ESCAPE + 1];
static int tcgone_state(int *state, int *current) {
    *state = tcgone_state_value;
    *current = tcgone_state_value != 1;
    return 1;
}
static unsigned char tcgone_cancel(void *manager, unsigned char force) {
    ++tcgone_calls;
    tcgone_allowed += ((unsigned char *)manager)[CGONE_ESCAPE]; /* X4 has a way out of the talk */
    tcgone_forced += force;
    return 1;
}
static void test_conversation_gone(void) {
    const int armed = cvo_armed;
    const unsigned owner = cvo_owner, dropped = pilot_dropped, absent = pilot_absent, delay = pilot_delay;
    const uint64_t from = pilot_drop_from[1], first = pilot_drop_from[0];
    int (*const state)(int *, int *) = cgone_state;
    char row[128];
    cgone_state = tcgone_state;
    cgone_cancel_test = tcgone_cancel;
    cgone_manager_test = tcgone_manager;
    tcgone_manager[CGONE_ESCAPE] = 1;
    cgone_next = 0;
    cgone_ended = cgone_refused = cgone_forbade = 0;
    tcgone_calls = tcgone_forced = tcgone_allowed = 0;
    cvo_armed = 1;
    pilot_dropped = pilot_absent = 0;
    pilot_delay = 3;
    /* everybody is there: a talk waits as long as its player likes */
    cvo_owner = 2;
    tcgone_state_value = CGONE_CHOICE;
    assert(!cgone_frame(90) && !tcgone_calls);
    /* player 2 is gone: their last row is step 99's, applied three steps later on every PC */
    pilot_drop_note(2u, 100);
    assert(!cgone_frame(102) && cgone_frame(103) == 2 && tcgone_calls == 1 && tcgone_forced == 1);
    assert(!cgone_forbade);
    /* X4 goes on to another choice: again, not at every step; this one a story forbids to leave */
    tcgone_manager[CGONE_ESCAPE] = 0;
    assert(!cgone_frame(104) && !cgone_frame(132) && !tcgone_manager[CGONE_ESCAPE]);
    assert(cgone_frame(133) == 2 && tcgone_calls == 2 && tcgone_allowed == 2 && cgone_forbade == 1);
    /* somebody speaks: X4 ends that itself; the menu the talk opened is waited for */
    tcgone_state_value = 4;
    assert(!cgone_frame(200));
    tcgone_state_value = CGONE_MENU;
    assert(cgone_frame(201) == 2 && tcgone_calls == 3);
    /* over; and another player's talk, or player 1's, is left alone */
    tcgone_state_value = 1;
    assert(!cgone_frame(300));
    tcgone_state_value = CGONE_CHOICE;
    cvo_owner = 3;
    assert(!cgone_frame(301));
    cvo_owner = 0;
    assert(!cgone_frame(302) && tcgone_calls == 3);
    /* a talk a script started for player 1, who is gone */
    pilot_drop_note(1u, 400);
    assert(cgone_frame(403) == 1 && tcgone_calls == 4 && cgone_ended == 4 && !cgone_refused);
    /* a new game counts from its own first step */
    assert(cgone_frame(3) == 0 && cgone_next == 433);
    assert(cgone_status(row, sizeof(row)) > 0 && !strcmp(row, "ended=4 refused=0 forbade=1 last=1"));
    cgone_state = state;
    cgone_cancel_test = NULL;
    cgone_manager_test = NULL;
    cgone_next = 0;
    cgone_last = 0;
    cgone_ended = cgone_refused = cgone_forbade = 0;
    cvo_armed = armed;
    cvo_owner = owner;
    pilot_dropped = dropped;
    pilot_absent = absent;
    pilot_delay = delay;
    pilot_drop_from[1] = from;
    pilot_drop_from[0] = first;
}
