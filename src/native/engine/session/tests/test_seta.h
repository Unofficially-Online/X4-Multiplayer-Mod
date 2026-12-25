/* session/seta.h on synthetic memory: the key's verdict and the activity for every slot, the arming's refusals, the
 * speed at the step boundary (waiting, the ramp up, full speed, the ramp down, an interruption and its hold, X4's own
 * cancel, a change of the players present), the conditions for a requesting player, the adapter's start for slots 2..N,
 * the sites (patched, read as X4's by other pins, checked, restored) and the speed word after the stop. */
#define TEST_SETA_PLAYER 0x8a700u
static unsigned char test_seta_p1[TEST_SETA_PLAYER], test_seta_p2[TEST_SETA_PLAYER],
        test_seta_p3[TEST_SETA_PLAYER];
static int test_seta_reason1, test_seta_reason2, test_seta_reason3;
static uint64_t test_seta_stall_tick;
static int test_seta_stall(uint64_t t) {
    return t == test_seta_stall_tick;
}
static unsigned test_seta_conds, test_seta_stops, test_seta_cancels, test_seta_sets;
static unsigned test_seta_stopped[PILOT_SLOTS + 1];
static void test_seta_activity_set(unsigned char *p, int a) {
    memcpy(p + SETA_ACTIVITY, &a, 4);
}
static int test_seta_activity(const unsigned char *p) {
    int a = 0;
    memcpy(&a, p + SETA_ACTIVITY, 4);
    return a;
}
static int test_seta_cond(void *player, void *unused, unsigned char check) {
    assert(!unused && !check);
    ++test_seta_conds;
    return player == (void *)test_seta_p1   ? test_seta_reason1
           : player == (void *)test_seta_p2 ? test_seta_reason2
           : player == (void *)test_seta_p3 ? test_seta_reason3
                                            : -1;
}
static void test_seta_stop(unsigned k, void *player) {
    ++test_seta_stops;
    ++test_seta_stopped[k];
    (void)player;
} /* the activity stays: md/modes.xml ends it a frame later */
static void test_seta_cancel(void *player, int reason, void *unused, unsigned char flag) {
    (void)player;
    (void)reason;
    (void)unused;
    (void)flag;
    ++test_seta_cancels;
    double w = 0;
    memcpy(&w, X4P(SPEED_RVA), 8);
    if (w != 1.0) {
        const double one = 1.0;
        memcpy(X4P(SPEED_RVA), &one, 8);
    } /* X4's cancel: normal speed when it was not */
}
static unsigned test_seta_charges;
static void test_seta_charged(void *unused, int activity) {
    assert(!unused && activity == 4);
    ++test_seta_charges;
}
static void test_seta_setter(void *player, int activity) {
    ++test_seta_sets;
    memcpy((unsigned char *)player + SETA_ACTIVITY, &activity, 4);
}
static double test_seta_word(void) {
    double w = 0;
    memcpy(&w, X4P(SPEED_RVA), 8);
    return w;
}
static void test_seta_word_set(double w) {
    memcpy(X4P(SPEED_RVA), &w, 8);
}
/* Sector loading on: each PC's world holds the shots and enemies of its own sectors, so X4 answers for one player
 * differently on two PCs. Played here with one state as either PC: this PC's own slot is 1, then 2. Armed, two present,
 * nobody asking, speed 1. */
static void test_seta_frames(uint64_t tick) {
    stats.issued = tick;
    seta_frame(test_seta_p1);
    seta_frame(test_seta_p2);
}
/* The step on player k's own PC while the players are apart: the Move of player k alone, the replay as on every PC. */
static void test_seta_frame_on(unsigned k, uint64_t tick) {
    stats.issued = tick;
    seta_end_votes();
    seta_frame(k == 1 ? test_seta_p1 : test_seta_p2);
}
static void test_seta_both(int activity) {
    test_seta_activity_set(test_seta_p1, activity);
    test_seta_activity_set(test_seta_p2, activity);
}
/* Player k's activity and its vote as every PC hears it from that player's own PC. */
static void test_seta_vote(unsigned k, int on) {
    test_seta_activity_set(k == 1 ? test_seta_p1 : test_seta_p2, on ? 4 : 0);
    seta_told(k, on ? SETA_TELL_ON : SETA_TELL_OFF);
}
/* The votes: read on the voter's own PC alone, counted on every PC from the records. This PC is player 2's at the start
 * and at the end; at rest both times. */
static void test_seta_apart_votes(uint64_t *at) {
    uint64_t t = *at;
    const uint64_t ended = seta_own_ended;
    const unsigned charges = test_seta_charges;
    const int reason2 = test_seta_reason2;
    test_seta_reason2 = 0;
    test_seta_activity_set(test_seta_p2, 4); /* its key */
    test_seta_frame_on(2, ++t);
    assert(!seta_book && seta_take() == SETA_TELL_ON && !seta_take() && seta_own_votes == 1);
    seta_step(++t);
    assert(!seta_request_mask); /* on its way */
    test_seta_frame_on(2, t);
    assert(!seta_take());
    seta_told(2, SETA_TELL_ON);
    test_seta_vote(1, 1);
    for (const uint64_t until = t + 80; t < until;) {
        seta_step(++t);
        test_seta_frame_on(2, t);
    }
    assert(seta_engaged && seta_speed == 6.0 && seta_book == 3 && test_seta_charges == charges + 1 &&
           !seta_take());
    /* The autopilot takes the travel drive, which takes the activity, on player 1's PC first: nothing happens there. */
    pstk_capture_slot = 1;
    test_seta_activity_set(test_seta_p2, 1);
    seta_step(++t);
    test_seta_frame_on(1, t);
    assert(seta_engaged && seta_speed == 6.0 && seta_request_mask == 3 && !seta_take());
    /* Later on player 2's own PC: told, and over on both at the replay's step. */
    pstk_capture_slot = 2;
    test_seta_frame_on(2, t);
    assert(seta_take() == SETA_TELL_OFF && !seta_take() && seta_own_votes == 2);
    seta_step(++t);
    assert(seta_engaged && seta_speed == 6.0);
    seta_told(2, SETA_TELL_OFF);
    seta_step(++t);
    assert(!seta_engaged && seta_cause == SETA_CAUSE_WITHDREW && seta_cause_mask == 2 && seta_veto == 1);
    test_seta_frame_on(2, t);
    assert(seta_own_ended == ended + 1 && !seta_told_ends && !seta_book);
    test_seta_both(0);
    for (const uint64_t until = t + 80; t < until;) {
        seta_step(++t);
        test_seta_frame_on(2, t);
    }
    assert(seta_at_rest() && seta_speed == 1.0 && !seta_take());
    /* A PC that still shows the vote of another PC's player ends that activity; the player's own PC leaves it. */
    test_seta_activity_set(test_seta_p2, 4);
    pstk_capture_slot = 1;
    test_seta_stops = 0;
    seta_told(2, SETA_TELL_OFF);
    test_seta_frame_on(1, t);
    assert(test_seta_stops == 1);
    pstk_capture_slot = 2;
    seta_told(2, SETA_TELL_OFF);
    test_seta_frame_on(2, t);
    assert(test_seta_stops == 1 && seta_take() == SETA_TELL_ON);
    test_seta_activity_set(test_seta_p2, 0);
    /* The own vote ended by a cancel: MD ends player 1's activity some frames later, no new vote until then. */
    test_seta_frame_on(2, t);
    test_seta_vote(2, 1);
    seta_told(2, 7);
    test_seta_frame_on(2, t);
    assert(seta_own_held && !seta_book && !seta_take());
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_frame_on(2, t);
    assert(!seta_own_held && !seta_take());
    seta_step(++t); /* the cancel noted above */
    test_seta_frame_on(2, t);
    assert(seta_at_rest());
    test_seta_reason2 = reason2;
    *at = t;
}
static void test_seta_apart(void) {
    const int loading_was = seta_loading_test;
    const int capturing_was = pstk_capturing;
    const unsigned slot_was = pstk_capture_slot;
    uint64_t t = 6000;
    test_seta_reason1 = test_seta_reason2 = 0;
    seta_loading_test = 1;
    pstk_capturing = 1;
    pstk_capture_slot = 1;
    test_seta_vote(1, 1);
    test_seta_vote(2, 1);
    for (; t < 6080; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0 && seta_engaged && seta_book == 3);
    /* Player 2 is under fire. Loading off: every PC asks X4 about every player and ends it at once; so two PCs whose
     * worlds differ would run at two speeds. */
    test_seta_reason2 = 10;
    test_seta_conds = test_seta_stops = 0;
    test_seta_frames(t);
    assert(test_seta_conds == 1 && !seta_cancel_mask && !test_seta_stops && !seta_own_reason &&
           !seta_take()); /* player 1's PC asks about player 1 alone */
    pstk_capture_slot = 2;
    test_seta_frames(t);
    assert(test_seta_conds == 2 && !seta_cancel_mask && !test_seta_stops && seta_own_reason == 10);
    assert(seta_take() == 10 && !seta_take() && seta_own_asks == 1); /* its record carries the reason, once */
    test_seta_frames(++t);
    assert(!seta_take()); /* on its way */
    test_seta_frames(t + SETA_ASK_AGAIN);
    assert(seta_take() == 10 && seta_own_asks == 2); /* no answer: once more */
    seta_step(++t);
    assert(seta_speed == 6.0 && seta_engaged); /* nothing has ended on either PC yet */
    /* The record's replay, on every PC at the same step: noted for the boundary, the activity ends behind it, also on
     * the PC that never runs player 2's Move. */
    stats.issued = t;
    seta_told(2, 10);
    assert(seta_cancel_mask == 2 && seta_last_slot == 2 && seta_last_reason == 10 && seta_own_told == 1 &&
           seta_told_ends == 2);
    test_seta_frames(t);
    assert(!test_seta_stops &&
           seta_told_ends == 2); /* a Move ends nothing: two PCs do not run the same ones */
    test_seta_frame_on(1, t);
    assert(test_seta_stops == 1 && test_seta_stopped[2] && !seta_told_ends && seta_own_ended == 1);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(++t);
    assert(seta_speed == 1.0 && !seta_engaged && seta_clear && seta_cause == SETA_CAUSE_INTERRUPT &&
           seta_cause_mask == 2 && seta_veto == 1 && seta_told_ends == 3 && !seta_at_rest());
    test_seta_frame_on(2, t); /* player 1's vote, on the PC that never runs its Move */
    assert(test_seta_stops == 2 && test_seta_stopped[1] && !seta_told_ends && seta_own_ended == 2);
    test_seta_both(0);
    seta_step(++t);
    test_seta_frames(t);
    assert(!seta_veto && !seta_own_asked && seta_at_rest());
    seta_told(2, 10); /* a second one that was on its way: the vote is over */
    assert(!seta_cancel_mask && seta_own_stale == 1 && seta_own_told == 1);
    test_seta_apart_votes(&t);
    /* A vote that waits for the others ends the same way; no join save is taken between the two. */
    test_seta_vote(2, 1);
    seta_step(++t);
    test_seta_stops = 0;
    seta_told(2, 7);
    assert(seta_told_ends == 2 && !seta_at_rest());
    seta_step(++t);
    assert(!seta_engaged && !seta_clear && seta_veto == 2 && seta_speed == 1.0);
    test_seta_frame_on(1, t);
    assert(test_seta_stops == 1);
    test_seta_frame_on(1, t);
    assert(test_seta_stops == 1 && !seta_told_ends); /* once */
    test_seta_both(0);
    seta_step(++t);
    /* The host alone decides: a player who has not voted ends a running SETA in danger only, told by its own PC. */
    seta_rule = SETA_RULE_HOST;
    test_seta_vote(1, 1);
    seta_step(++t);
    assert(seta_engaged);
    test_seta_reason2 = 12;
    test_seta_frames(t);
    assert(!seta_take());
    seta_told(2, 12);
    assert(!seta_cancel_mask);
    test_seta_reason2 = 7;
    test_seta_frames(t);
    assert(!seta_cancel_mask && seta_take() == 7);
    seta_told(2, 7);
    assert(seta_cancel_mask == 2 && !seta_told_ends);
    seta_step(++t);
    assert(!seta_engaged && seta_cause == SETA_CAUSE_INTERRUPT);
    test_seta_both(0);
    seta_step(++t);
    test_seta_frame_on(1, t);
    seta_rule = SETA_RULE_ALL;
    /* The start: the asking player's PC does not send it while X4 refuses it for its world; what was sent starts on
     * every PC, whatever X4 says of that player there. No SETA and no controls refuse on every PC as ever. */
    test_seta_reason2 = 12;
    test_seta_frames(t);
    {
        const LONG64 refused = seta_refused;
        const uint64_t kept = seta_own_kept;
        assert(seta_start_kept() && seta_own_kept == kept + 1 && seta_refused == refused + 1);
        assert(seta_may_start(test_seta_p2) && !seta_md_available(test_seta_p2, NULL, 1));
        test_seta_activity_set(test_seta_p2, 4);
        assert(!seta_start_kept()); /* the key turns it off */
        test_seta_activity_set(test_seta_p2, 0);
        const int own_was[2] = {1, 4};
        for (unsigned i = 0; i < 2; i++) {
            test_seta_reason2 = own_was[i];
            test_seta_frames(t);
            assert(!seta_start_kept() && !seta_may_start(test_seta_p2) &&
                   seta_md_available(test_seta_p2, NULL, 1) == own_was[i]);
        }
        test_seta_reason2 = -1; /* a fault: not available */
        assert(!seta_may_start(test_seta_p2) && seta_md_available(test_seta_p2, NULL, 1) == 1);
        test_seta_reason2 = 12;
        test_seta_frames(t);
        seta_loading_test = 0; /* loading off: as ever */
        assert(!seta_start_kept() && !seta_may_start(test_seta_p2) &&
               seta_md_available(test_seta_p2, NULL, 1) == 12);
        seta_loading_test = 1;
    }
    {
        char status[768];
        assert(seta_status(status, sizeof(status)) > 0 &&
               strstr(status, " own=12 asks=3 told=4 stale=2 kept=1 ended=6 book=0x0 votes=3 restored="));
        seta_loading_test = 0;
        assert(seta_status(status, sizeof(status)) > 0 && !strstr(status, " asks="));
        seta_loading_test = 1;
    }
    /* The record: the SETA key's event with a reason, for every slot; taken out at the replay, so no handler sees it. */
    {
        pstk_record r, d;
        unsigned char b[PSTK_BYTES_MAX];
        memset(&r, 0, sizeof(r));
        r.count = 3;
        r.events[0] = (pstk_event){PSTK_STATE, 0x11, 1};
        r.events[1] = (pstk_event){PSTK_ACTION, PSTK_ACTION_SETA, 10};
        r.events[2] = (pstk_event){PSTK_ACTION, PSTK_ACTION_SETA, 0};
        const unsigned n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && d.count == 3 && d.events[1].value == 10 &&
               pstk_slot_record_ok(&d, 1) && pstk_slot_record_ok(&d, 2));
        test_seta_vote(1, 1);
        pstk_seta_told(1, &d);
        assert(d.count == 2 && d.events[0].id == 0x11 && d.events[1].id == PSTK_ACTION_SETA &&
               !d.events[1].value && seta_cancel_mask == 1 && seta_last_slot == 1);
        test_seta_activity_set(test_seta_p1, 0);
        seta_step(++t);
        test_seta_frame_on(1, t);
        r.events[1].value = PSTK_SETA_REASONS + 1;
        assert(!pstk_decode(b, pstk_encode(&r, b), &d));
        r.events[1] = (pstk_event){PSTK_ACTION, 0x12f, 10};
        assert(!pstk_decode(b, pstk_encode(&r, b), &d)); /* no other key carries a value */
    }
    /* A save that holds votes: every PC loaded the same ones; cleared at the first step, before any record. */
    test_seta_both(4);
    seta_present_seen = 0;
    seta_step(1);
    assert(seta_clear && seta_cause == SETA_CAUSE_START && seta_book == 3 && seta_veto == 3 &&
           !seta_at_rest());
    seta_step(2);
    assert(!seta_engaged && seta_told_ends == 3);
    test_seta_stops = 0;
    test_seta_frame_on(1, 2);
    assert(test_seta_stops == 2 && !seta_book && !seta_take());
    test_seta_both(0);
    seta_step(++t);
    test_seta_frame_on(1, t);
    assert(seta_at_rest());
    seta_loading_test = 0;
    seta_told(1, 10);
    assert(!seta_cancel_mask); /* loading off: nobody tells */
    seta_loading_test = loading_was;
    pstk_capturing = capturing_was;
    pstk_capture_slot = slot_was;
    test_seta_reason1 = test_seta_reason2 = 0;
    test_seta_both(0);
    seta_step(++t);
    assert(seta_at_rest());
}
static void test_seta(void) {
    const uint64_t issued_was = stats.issued;
    const int loading_was = seta_loading_test;
    seta_loading_test = 0; /* sector loading off, but in test_seta_apart */
    const DWORD ui_was = ui_thread;
    const uint32_t active_was = stats.active;
    const int pnat_was = pnat_armed, mode_was = pnat_mode, uirep_was = uirep_armed, pilot_was = pilot_armed,
              pins_was = seta_pins_checked;
    const unsigned families_was = uirep_families, count_was = pilot_slot_count, clients_was = wire_clients,
                   hz_was = gate_tick_hz;
    const pslot_slot slot2_was = pslots[2], slot3_was = pslots[3];
    unsigned char *p1_was = pslot_p1;
    const uirep_fns fn_was = uirep_fn;
    unsigned char sites_was[SETA_SITES][5];
    for (unsigned i = 0; i < SETA_SITES; i++) {
        unsigned char *at = X4P(seta_sites[i].call);
        memcpy(sites_was[i], at, 5);
        const int32_t rel = (int32_t)((int64_t)seta_sites[i].target - (int64_t)(seta_sites[i].call + 5u));
        at[0] = 0xe8;
        memcpy(at + 1, &rel, 4); /* each site a call of its target, as in X4 */
    }
    memset(test_seta_p1, 0, sizeof(test_seta_p1));
    memset(test_seta_p2, 0, sizeof(test_seta_p2));
    memset(test_seta_p3, 0, sizeof(test_seta_p3));
    memset(&pslots[2], 0, sizeof(pslots[2]));
    memset(&pslots[3], 0, sizeof(pslots[3]));
    pslots[2].player = test_seta_p2;
    pslot_p1 = test_seta_p1;
    pilot_armed = 0;
    wire_clients = 2;
    gate_tick_hz = 30;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 0;
    test_seta_word_set(1.0);
    *X4P(SETA_REDUCED_ON) = 0;
    uirep_fn.set_activity = test_seta_setter;
    uirep_fn.stop = NULL;
    seta_cond_test = test_seta_cond;
    seta_stop_test = test_seta_stop;
    seta_cancel_test = test_seta_cancel;
    seta_charged_test = test_seta_charged;
    seta_stall_test = test_seta_stall;
    test_seta_stall_tick = 0;
    pnat_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    uirep_armed = 1;
    uirep_families = UIREP_FAMILY_TRAVEL;
    seta_pins_checked = 1;
    /* Not armed: the key refused for everybody, the start of the activity too; its stop passes for slot 1. */
    assert(!seta_armed && pstk_verdict(PSTK_ACTION, 0xe1) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 1) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 2) == PSTK_REFUSE);
    assert(!uirep_activity_valid(1, 4, 0) && !uirep_activity_valid(2, 4, 0) &&
           !uirep_activity_valid(2, 4, 1) && uirep_activity_valid(1, 4, 1));
    assert(seta_speed_ok());
    test_seta_word_set(6.0);
    assert(!seta_speed_ok());
    test_seta_word_set(1.0);
    /* Arming: the stock slots and the travel family, the frame thread before the first tick, X4's stop, normal speed,
     * the pins. */
    pnat_armed = 0;
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "needs_stock_and_travel"));
    pnat_armed = 1;
    uirep_families = 0;
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "needs_stock_and_travel"));
    uirep_families = UIREP_FAMILY_TRAVEL;
    stats.issued = 1;
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "late_or_thread"));
    stats.issued = 0;
    test_seta_word_set(0.5);
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "speed_not_normal"));
    test_seta_word_set(1.0);
    *X4P(SETA_REDUCED_ON) = 1;
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "speed_not_normal"));
    *X4P(SETA_REDUCED_ON) = 0;
    seta_pins_checked = -1;
    assert(!seta_arm(SETA_RULE_ALL, 0) && !strcmp(seta_why, "pins"));
    seta_pins_checked = 1;
    assert(!seta_arm(0, 0) && !strcmp(seta_why, "rule") && !seta_arm(5, 0) &&
           !seta_arm(SETA_RULE_ALL, 1u << PILOT_SLOTS));
    assert(seta_arm(SETA_RULE_ALL, 0) && seta_armed && seta_arm(SETA_RULE_ALL, 0) &&
           !seta_arm(SETA_RULE_HOST, 0) && !seta_arm(SETA_RULE_ALL, 1) && !strcmp(seta_why, "-") &&
           seta_at_rest() && seta_rule == SETA_RULE_ALL); /* a re-arm: only the same rule */
    /* Every site a call of its stub now; another module's pin over a site reads X4's own call. */
    for (unsigned i = 0; i < SETA_SITES; i++) {
        const unsigned char *at = X4P(seta_sites[i].call);
        int32_t rel = 0;
        memcpy(&rel, at + 1, 4);
        assert(seta_patched[i] && at[0] == 0xe8 && at + 5 + rel == seta_page + i * SETA_STUB &&
               seta_page[i * SETA_STUB] == 0x48 && seta_page[i * SETA_STUB + 10] == 0xff);
        unsigned char copy[16];
        memcpy(copy, at - 4, 16);
        assert(seta_overlaps(at - 4, 16) && !seta_overlaps(at + 5, 4));
        seta_unpatch_copy(at - 4, copy, 16);
        int32_t back = 0;
        memcpy(&back, copy + 5, 4);
        assert(copy[4] == 0xe8 && X4REL(seta_sites[i].call + 5u, back) == seta_sites[i].target);
    }
    assert(seta_check());
    /* Armed: the key rides the record for every slot; the activity's start and stop are valid for every slot. */
    assert(pstk_verdict(PSTK_ACTION, 0xe1) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 1) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_ACTION, 0xe1, 2) == PSTK_REPLAY);
    assert(uirep_activity_valid(1, 4, 0) && uirep_activity_valid(2, 4, 0) && uirep_activity_valid(2, 4, 1));
    /* The adapter's start for slot 2: md/modes.xml's test (no SETA device: reason 1; not at the controls: 4) refuses;
     * any other reason starts it (the frame's test ends it at once). */
    test_seta_reason2 = 1;
    test_seta_sets = 0;
    uirep_adapter_start(&pslots[2], 4);
    assert(!test_seta_sets && !test_seta_activity(test_seta_p2) && seta_refused == 1);
    test_seta_reason2 = 4;
    uirep_adapter_start(&pslots[2], 4);
    assert(!test_seta_sets && seta_refused == 2);
    test_seta_reason2 = 0;
    uirep_adapter_start(&pslots[2], 4);
    assert(test_seta_sets == 1 && test_seta_activity(test_seta_p2) == 4);
    uirep_adapter_stop(&pslots[2], 4);
    assert(test_seta_sets == 2 && !test_seta_activity(test_seta_p2));
    test_seta_reason2 = 7;
    uirep_adapter_start(&pslots[2], 4);
    assert(test_seta_sets == 2 && seta_refused == 3); /* hit: no start either */
    /* MD's player.timewarp.available (slot 1's start in md/modes.xml) gets the same answer, never the UI's. */
    assert(seta_md_available(test_seta_p2, NULL, 1) == 7 && seta_md_available(test_seta_p1, NULL, 1) == 0 &&
           seta_md_asks == 2);
    test_seta_reason2 = 0;
    /* The boundary: nobody asks, speed 1. */
    seta_step(1);
    assert(seta_speed == 1.0 && test_seta_word() == 1.0 && gate_step_speed == 1.0 &&
           gate_step_dt() == gate_tick_dt() && seta_present_mask == 3 && !seta_request_mask);
    /* Player 1 asks alone: the session waits, speed 1. */
    test_seta_activity_set(test_seta_p1, 4);
    for (uint64_t t = 2; t <= 10; t++) {
        seta_step(t);
        assert(seta_speed == 1.0 && !seta_engaged && seta_request_mask == 1 && test_seta_word() == 1.0);
    }
    /* Player 2 asks too: the ramp up, 75 ticks to X4's 6.0, smooth and rising; then full speed, the step 6/30 s. */
    test_seta_activity_set(test_seta_p2, 4);
    {
        double last = 1.0;
        for (uint64_t t = 11; t < 11 + 75; t++) {
            seta_step(t);
            assert(seta_engaged && seta_speed > last && seta_speed <= 6.0 && test_seta_word() == seta_speed &&
                   seta_written == seta_speed);
            last = seta_speed;
        }
        assert(seta_speed == 6.0 && !seta_ramp_n && seta_engages == 1);
    }
    seta_step(86);
    assert(seta_speed == 6.0 && gate_step_speed == 6.0 && gate_step_dt() == gate_tick_dt() * 6.0 &&
           seta_speed_ok() && !seta_at_rest());
    /* Player 2 turns it off while SETA runs: a cancel. X4's ramp down (15 ticks), and every vote ends: player 1's activity
     * stops in this step's frame (stand-in: md/modes.xml takes it off a frame later), its request held until then. */
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_stops = 0;
    seta_step(87);
    assert(!seta_engaged && seta_clear && seta_cause == SETA_CAUSE_WITHDREW && seta_cause_mask == 2 &&
           seta_cause_tick == 87 && seta_veto == 1 && seta_clears == 1 && seta_ramp_n && seta_drops == 1);
    stats.issued = 87;
    seta_frame(test_seta_p1);
    assert(test_seta_stops == 1 && test_seta_stopped[1] == 1); /* the frame ends player 1's vote */
    seta_frame(test_seta_p2);
    assert(test_seta_stops == 1); /* (not asking) */
    {
        double last = seta_speed;
        for (uint64_t t = 88; t < 102; t++) {
            seta_step(t);
            assert(!seta_engaged && !seta_clear && seta_speed <= last && seta_speed >= 1.0 && seta_veto == 1);
            last = seta_speed;
        }
        assert(seta_speed == 1.0 && !seta_ramp_n);
    }
    test_seta_activity_set(test_seta_p1, 0);
    seta_step(102);
    assert(!seta_veto && !seta_request_mask && !seta_engaged);
    /* Both vote again: up to 6. */
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    for (uint64_t t = 103; t < 103 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0 && seta_engages == 2);
    /* An interruption (X4's conditions for a voter, in its Move): noted, its activity ended; at the boundary the speed is 1
     * at once and every vote ends (player 1's in the frame); the requests still on are held until they were off. */
    stats.issued = 183;
    test_seta_reason1 = 0;
    test_seta_reason2 = 10;
    test_seta_conds = 0;
    test_seta_stops = 0;
    seta_frame(test_seta_p1);
    assert(test_seta_conds == 1 && !test_seta_stops && test_seta_charges == 1 &&
           seta_charged); /* md/modes.xml: full speed */
    seta_frame(test_seta_p1);
    assert(test_seta_charges == 1); /* once */
    test_seta_conds = 1;
    seta_frame(test_seta_p2);
    assert(test_seta_conds == 2 && test_seta_stops == 1 && test_seta_stopped[2] == 1 &&
           seta_cancel_mask == 2 && seta_last_slot == 2 && seta_last_reason == 10 && seta_last_tick == 183 &&
           seta_interrupts == 1);
    assert(seta_speed_ok()); /* the word is still the gate's */
    seta_step(184);
    assert(seta_speed == 1.0 && test_seta_word() == 1.0 && !seta_engaged && seta_veto == 3 &&
           seta_forced == 1 && !seta_cancel_mask && seta_clear && seta_cause == SETA_CAUSE_INTERRUPT &&
           seta_cause_mask == 2 && seta_clears == 2);
    test_seta_reason2 = 0;
    seta_frame(test_seta_p1);
    assert(test_seta_stopped[1] == 2); /* player 1's vote ends too */
    seta_step(185);
    assert(!seta_engaged && seta_veto == 3 && !seta_clear); /* still on: held */
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(186);
    assert(!seta_veto);
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    seta_step(187);
    assert(seta_engaged && seta_speed > 1.0);
    for (uint64_t t = 188; t < 188 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0);
    /* X4's own cancel (the STOP key in slot 2's replay): X4's speed back to 1 in the frame, noted for slot 2; the word
     * passes stop 3 until the boundary, which drops the speed at once and ends every vote. */
    seta_cancel(test_seta_p2, 9, NULL, 0);
    assert(test_seta_cancels == 1 && test_seta_word() == 1.0 && seta_cancel_mask == 2 &&
           seta_last_reason == 9 && seta_x4_cancels == 1 && seta_speed_ok());
    seta_step(268);
    assert(seta_speed == 1.0 && seta_veto == 3 && !seta_engaged && seta_cause == SETA_CAUSE_INTERRUPT &&
           seta_clears == 3);
    seta_cancel(test_seta_p1, 9, NULL, 0);
    assert(test_seta_cancels == 2 && !seta_cancel_mask &&
           seta_x4_cancels == 2); /* at speed 1: nothing to note */
    test_seta_word_set(6.0);
    assert(!seta_speed_ok());
    test_seta_word_set(1.0); /* any other change of the word is foreign */
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(269);
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    for (uint64_t t = 270; t < 270 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0);
    /* A third player arrives (present, not asking): a cancel, at once. When it leaves again the votes are gone too: SETA
     * does not start because the one who had not asked left (it once did). */
    pslots[3].player = test_seta_p3;
    wire_clients = 3;
    seta_step(350);
    assert(seta_speed == 1.0 && !seta_engaged && seta_present_mask == 7 && seta_forced == 3 &&
           seta_cause == SETA_CAUSE_JOINED && seta_cause_mask == 4 && seta_veto == 3);
    wire_clients = 2;
    seta_step(351);
    assert(!seta_engaged && seta_speed == 1.0 && seta_cause == SETA_CAUSE_LEFT && seta_cause_mask == 4 &&
           seta_clears == 5);
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(352);
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    for (uint64_t t = 353; t < 353 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0);
    /* A presence change while nobody asks: nothing to end, no cause recorded. */
    /* The relay's stall mark on a tick: a cancel at once. */
    test_seta_stall_tick = 433;
    seta_step(433);
    assert(seta_speed == 1.0 && !seta_engaged && seta_cause == SETA_CAUSE_STALL && !seta_cause_mask &&
           seta_clears == 6);
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(434);
    {
        const uint64_t clears = seta_clears;
        test_seta_stall_tick = 435;
        seta_step(435);
        assert(seta_clears == clears && seta_cause == SETA_CAUSE_STALL);
    } /* idle: nothing */
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    for (uint64_t t = 436; t < 436 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0 && seta_engaged);
    /* The receipt's part: the rule, running, the held requests. */
    {
        char part[32];
        assert(seta_frame_text(part, sizeof(part)) > 0 && !strcmp(part, "|V1.1.0.0"));
        assert(seta_frame_text(part, 4) < 0);
    }
    /* The checks: a site that is not ours any more, reduced speed mode on. */
    assert(seta_check());
    {
        unsigned char *at = X4P(seta_sites[SETA_SITE_ENTER].call);
        const unsigned char keep = at[1];
        at[1] ^= 1;
        assert(!seta_check() && !strcmp(seta_why, "site_lost"));
        at[1] = keep;
        seta_failures = 0;
        seta_why = "-";
    }
    *X4P(SETA_REDUCED_ON) = 1;
    assert(!seta_check() && !strcmp(seta_why, "reduced_speed"));
    *X4P(SETA_REDUCED_ON) = 0;
    seta_failures = 0;
    seta_why = "-";
    {
        char status[768];
        assert(seta_status(status, sizeof(status)) > 0 &&
               strstr(status,
                      "armed=1 rule=all skip=0x0 speed=6.0000 engaged=1 present=0x3 requests=0x3 veto=0x0 ") &&
               strstr(status, " engages=6 drops=1 forced=4 interrupts=2 x4_cancels=2 last=2:9@183 ") &&
               strstr(status, " refused=3 md_asks=2 ") && strstr(status, " clears=6 cause=5:0x0@433 "));
    }
    /* The rules. Majority (three players present): two votes run it; a third voting changes nothing; a player who has not
     * voted ends it when X4 says it is in danger (reason 10), not for its other reasons (4: not at the controls). */
    pslots[3].player = test_seta_p3;
    wire_clients = 3;
    seta_rule = SETA_RULE_MAJORITY;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    seta_step(600);
    seta_step(601);
    assert(!seta_engaged && seta_speed == 1.0 && !seta_veto);
    test_seta_activity_set(test_seta_p1, 4);
    seta_step(602);
    assert(!seta_engaged); /* 1 of 3 */
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(603);
    assert(seta_engaged); /* 2 of 3 */
    for (uint64_t t = 604; t < 604 + 80; t++) {
        seta_step(t);
    }
    assert(seta_speed == 6.0);
    test_seta_activity_set(test_seta_p3, 0);
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(684);
    assert(seta_engaged && seta_speed == 6.0); /* (3's vote stays) */
    stats.issued = 685;
    test_seta_reason2 = 4;
    test_seta_conds = 0;
    seta_frame(test_seta_p2);
    assert(test_seta_conds == 1 && !seta_cancel_mask);
    test_seta_reason2 = 10;
    seta_frame(test_seta_p2);
    assert(test_seta_conds == 2 && seta_cancel_mask == 2 && seta_last_slot == 2);
    {
        const unsigned stops = test_seta_stops;
        seta_step(686);
        assert(!seta_engaged && seta_speed == 1.0 && seta_cause == SETA_CAUSE_INTERRUPT &&
               seta_cause_mask == 2 && seta_veto == 5 && test_seta_stops == stops);
    }
    test_seta_reason2 = 0;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p3, 0);
    seta_step(687);
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(688);
    assert(seta_engaged);
    for (uint64_t t = 689; t < 689 + 80; t++) {
        seta_step(t);
    }
    test_seta_activity_set(test_seta_p3, 0);
    seta_step(769);
    assert(!seta_engaged && seta_cause == SETA_CAUSE_WITHDREW &&
           seta_cause_mask == 4); /* a voter's own off */
    /* Host (slot 1) alone: its vote runs it for the three; another player's vote does not; another player who voted and
     * turns it off ends it. */
    seta_rule = SETA_RULE_HOST;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 770; t < 790; t++) {
        seta_step(t);
    }
    assert(!seta_engaged && seta_speed == 1.0 && !seta_veto);
    test_seta_activity_set(test_seta_p2, 4);
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(790);
    assert(!seta_engaged); /* not the host */
    test_seta_activity_set(test_seta_p1, 4);
    seta_step(791);
    assert(seta_engaged);
    test_seta_activity_set(test_seta_p2, 0);
    seta_step(792);
    assert(!seta_engaged && seta_cause == SETA_CAUSE_WITHDREW && seta_cause_mask == 2 && seta_veto == 5);
    /* Off: never runs; every start refused with X4's "no SETA" (MD's check and the adapter). */
    seta_rule = SETA_RULE_OFF;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 793; t < 810; t++) {
        seta_step(t); /* (the host's off: X4's ramp down, 15 ticks) */
    }
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(810);
    assert(!seta_engaged && seta_speed == 1.0);
    {
        const LONG64 refused = seta_refused;
        assert(seta_md_available(test_seta_p1, NULL, 1) == 1 && seta_refused == refused + 1);
        test_seta_activity_set(test_seta_p2,
                               0); /* (the adapter starts only an activity the player does not have) */
        test_seta_sets = 0;
        uirep_adapter_start(&pslots[2], 4);
        assert(!test_seta_sets && seta_refused == refused + 2 && !test_seta_activity(test_seta_p2));
        test_seta_activity_set(test_seta_p2, 4);
    }
    {
        char part[32];
        assert(seta_frame_text(part, sizeof(part)) > 0 && !strcmp(part, "|V4.0.0.0"));
    }
    /* A parked host or server slot (present, nobody plays it) never votes: no rule counts it, none of its X4 conditions
     * ends a running SETA, and the host that decides is the lowest present slot that plays. Slot 1 parked, three present. */
    seta_skip = 1;
    seta_rule = SETA_RULE_ALL;
    wire_clients = 3;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 820; t < 840; t++) {
        seta_step(t);
    }
    assert(!seta_engaged && !seta_veto && seta_speed == 1.0);
    test_seta_activity_set(test_seta_p2, 4);
    seta_step(840);
    assert(!seta_engaged);
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(841);
    assert(seta_engaged); /* all: both players (slot 1 never asks) */
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 842; t < 870; t++) {
        seta_step(t);
    }
    assert(!seta_engaged && seta_speed == 1.0 && !seta_veto);
    seta_rule = SETA_RULE_MAJORITY;
    test_seta_activity_set(test_seta_p2, 4);
    seta_step(870);
    assert(!seta_engaged); /* 1 of the 2 players: no majority */
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(871);
    assert(seta_engaged);
    {
        const unsigned conds = test_seta_conds;
        stats.issued = 871;
        test_seta_reason1 = 10;
        seta_frame(test_seta_p1);
        assert(test_seta_conds == conds && !seta_cancel_mask); /* the parked slot is not tested */
        test_seta_reason1 = 0;
    }
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 872; t < 900; t++) {
        seta_step(t);
    }
    assert(!seta_engaged && seta_speed == 1.0);
    seta_rule = SETA_RULE_HOST;
    test_seta_activity_set(test_seta_p3, 4);
    seta_step(900);
    assert(!seta_engaged); /* not the host */
    test_seta_activity_set(test_seta_p2, 4);
    seta_step(901);
    assert(seta_engaged); /* slot 2: the lowest present slot that plays */
    {
        char part[32];
        assert(seta_frame_text(part, sizeof(part)) > 0 && !strcmp(part, "|V3.1.0.1"));
    }
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    for (uint64_t t = 902; t < 930; t++) {
        seta_step(t);
    }
    assert(!seta_engaged && seta_speed == 1.0);
    seta_skip = 0;
    test_seta_activity_set(test_seta_p1, 4);
    test_seta_activity_set(test_seta_p2, 4);
    test_seta_activity_set(test_seta_p3, 4);
    /* A session whose first step finds votes (a save taken while players asked): a cancel at tick 1. */
    seta_rule = SETA_RULE_ALL;
    seta_present_seen = 0;
    wire_clients = 2;
    seta_step(1);
    assert(!seta_engaged && seta_clear && seta_cause == SETA_CAUSE_START && seta_cause_mask == 3);
    seta_present_seen = 0;
    test_seta_activity_set(test_seta_p1, 0);
    test_seta_activity_set(test_seta_p2, 0);
    test_seta_activity_set(test_seta_p3, 0);
    seta_veto = 0;
    seta_step(1);
    assert(!seta_clear && seta_cause == SETA_CAUSE_START); /* none: nothing to end */
    /* a joiner's first step is later than 1: no cancel of its own (the session's presence change decides) */
    seta_present_seen = 0;
    test_seta_activity_set(test_seta_p1, 4);
    {
        const uint64_t c = seta_clears;
        seta_step(5000);
        assert(seta_clears == c && !seta_clear);
    }
    test_seta_activity_set(test_seta_p1, 0);
    seta_step(5001);
    test_seta_apart();
    /* The stall mark itself: a stock record of tick t that says its client stood still (PSTK_FLAG_HITCH), consumed or not;
     * another tick's record or one without the flag is none; a slot outside the stock mask is not read. */
    {
        const unsigned mask_was = pstk_slot_mask;
        const pstk_staged e2 = pstk_ring[1][7000 % PSTK_RING], e1 = pstk_ring[0][7000 % PSTK_RING];
        seta_stall_test = NULL;
        pstk_slot_mask = 3;
        memset(&pstk_ring[0][7000 % PSTK_RING], 0, sizeof(pstk_staged));
        memset(&pstk_ring[1][7000 % PSTK_RING], 0, sizeof(pstk_staged));
        pstk_staged *s = &pstk_ring[1][7000 % PSTK_RING];
        s->tick = 7000;
        s->length = PSTK_HEAD;
        s->bytes[0] = PSTK_VERSION;
        s->bytes[1] = PSTK_FLAG_CURSOR;
        assert(!seta_stall_at(7000));
        s->bytes[1] |= PSTK_FLAG_HITCH;
        assert(seta_stall_at(7000) && !seta_stall_at(7000 + PSTK_RING));
        s->present = 0;
        assert(seta_stall_at(7000)); /* consumed: its bytes stay */
        pstk_slot_mask = 1;
        assert(!seta_stall_at(7000));
        pstk_ring[1][7000 % PSTK_RING] = e2;
        pstk_ring[0][7000 % PSTK_RING] = e1;
        pstk_slot_mask = mask_was;
        seta_stall_test = test_seta_stall;
    }
    /* The stop: X4's calls back, the speed the gate wrote back to normal. */
    seta_restore();
    assert(!seta_armed && seta_restored && test_seta_word() == 1.0 && gate_step_speed == 1.0);
    for (unsigned i = 0; i < SETA_SITES; i++) {
        const unsigned char *at = X4P(seta_sites[i].call);
        int32_t rel = 0;
        memcpy(&rel, at + 1, 4);
        assert(!seta_patched[i] && at[0] == 0xe8 &&
               X4REL(seta_sites[i].call + 5u, rel) == seta_sites[i].target && !seta_overlaps(at, 5));
    }
    assert(pstk_verdict(PSTK_ACTION, 0xe1) == PSTK_REFUSE && !uirep_activity_valid(2, 4, 0) &&
           seta_speed_ok());
    /* A gate stopped while at speed 1 leaves the word alone. */
    seta_cond_test = NULL;
    seta_stop_test = NULL;
    seta_cancel_test = NULL;
    seta_charged_test = NULL;
    seta_stall_test = NULL;
    seta_pins_checked = pins_was;
    seta_reset();
    seta_rule = SETA_RULE_ALL;
    seta_why = "off";
    for (unsigned i = 0; i < SETA_SITES; i++) {
        memcpy(X4P(seta_sites[i].call), sites_was[i], 5);
    }
    uirep_fn = fn_was;
    pslots[2] = slot2_was;
    pslots[3] = slot3_was;
    pslot_p1 = p1_was;
    pilot_slot_count = count_was;
    wire_clients = clients_was;
    gate_tick_hz = hz_was;
    uirep_families = families_was;
    uirep_armed = uirep_was;
    pnat_armed = pnat_was;
    pnat_mode = mode_was;
    pilot_armed = pilot_was;
    stats.issued = issued_was;
    ui_thread = ui_was;
    stats.active = active_was;
    seta_loading_test = loading_was;
    printf("seta: the key and the activity for every slot when armed, the arming's refusals, the speed at the boundary "
           "(waiting, ramp up, 6x, a voter's off, an interruption, X4's cancel, a join and a leave, the relay's stall, a save's votes: "
           "each a cancel of every vote; the rules all, majority, host, off; the receipt's part), the conditions, "
           "the adapter's start, sector loading on (each PC judges its own player), the sites, the checks, the restore PASS\n");
}
/* The image: the pinned code, each site a call of its target, X4's own numbers (6.0, 2.5 s up, 0.5 s down), the
 * conditions' reason codes where docs/SETA.md names them, and FrameTick's dt * speed. */
/* A RIP-relative operand's address in the mapped image: the build's RVA of the instruction's end plus its displacement.
 * X4's constants and data are not all in the build table's ranges (code is), so X4REL would answer X4_NO_RVA for them
 * on a later build; the build's own address is what the instruction reads. */
static const unsigned char *test_seta_rip(unsigned end900, int32_t rel) {
    return image + (size_t)((int64_t)x4_rva(end900) + rel);
}
static void test_seta_native_image(const char *path) {
    unsigned char *prior = image;
    const int pins_was = seta_pins_checked;
    image = test_pmath_map(path);
    seta_pins_checked = 0;
    assert(seta_pins());
    for (unsigned i = 0; i < SETA_SITES; i++) {
        assert(seta_site_ok(i));
    }
    {
        const unsigned char *at = X4P(0x72d45bu);
        uint64_t bits = 0;
        double v = 0;
        memcpy(&bits, at + 2, 8);
        memcpy(&v, &bits, 8);
        assert(at[0] == 0x48 && at[1] == 0xb9 && v == SETA_FACTOR);
    } /* movabs rcx,6.0: the ramp's target */
    {
        const unsigned char *at = X4P(0x72d43bu);
        int32_t rel = 0;
        double v = 0;
        memcpy(&rel, at + 4, 4); /* addsd xmm1,[2.5]: the ramp up */
        assert(at[0] == 0xf2 && at[1] == 0x0f && at[2] == 0x58);
        memcpy(&v, test_seta_rip(0x72d43bu + 8u, rel), 8);
        assert(v == SETA_UP_S);
    }
    {
        const unsigned char *at = X4P(0x72d7fdu);
        int32_t rel = 0;
        double v = 0;
        memcpy(&rel, at + 4, 4); /* addsd xmm0,[0.5]: the ramp down */
        assert(at[0] == 0xf2 && at[1] == 0x0f && at[2] == 0x58);
        memcpy(&v, test_seta_rip(0x72d7fdu + 8u, rel), 8);
        assert(v == SETA_DOWN_S);
    }
    {
        const unsigned char *at = X4P(0x72cf28u);
        int32_t four = 0;
        memcpy(&four, at + 1, 4);
        assert(at[0] == 0xb8 && four == 4);
    } /* not at the controls */
    {
        const unsigned char *at = X4P(0xcdb12au);
        assert(at[0] == 0x41 && at[1] == 0xb0 && at[2] == 0x01);
    } /* MD asks with check=1 */
    {
        const unsigned char *at = X4P(0x72d215u);
        int32_t one = 0;
        memcpy(&one, at + 1, 4);
        assert(at[0] == 0xb8 && one == 1);
    } /* no SETA */
    {
        const unsigned char *at = X4P(SETA_ADVANCE);
        int32_t rel = 0;
        memcpy(&rel, at + 3 + 4, 4); /* mulsd xmm0,[speed] */
        assert(at[3] == 0xf2 && at[4] == 0x0f && at[5] == 0x59 &&
               test_seta_rip(SETA_ADVANCE + 11u, rel) == X4P(SPEED_RVA));
    }
    seta_pins_checked = pins_was;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("seta native image: pins, the six call sites, MD's check=1, X4's 6.0 / 2.5 s / 0.5 s, reasons 1 and 4, FrameTick's dt * speed PASS\n");
}
