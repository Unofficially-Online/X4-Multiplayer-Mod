/* The hold of a consistency stop in a game known out of sync (core/gate/split_hold.h, split_hold_pilot.h):
 * each class member is held apart and fires in sync; a local fault of the same module fires in both; one
 * STOP_HELD row per reason per SPLIT_HOLD_ROW_STEPS steps; a stop resets the verdict; the pilot family's
 * refusal clears its latches and the counter that would stop the next tick body. */
static void test_split_hold_class(void) {
    char row[SPLIT_HOLD_ROW_BYTES];
    gate_split_reset();
    while (gate_split_next_row(row, sizeof(row))) {
    }
    const LONG64 held = gate_split.held;
    /* In sync: every stop fires. */
    assert(!gate_split_hold_at(155u, "stock_controller_changed", 1000));
    assert(!gate_split_hold_at(163u, "player_killed", 1000));
    assert(gate_split.held == held && !gate_split_next_row(row, sizeof(row)));
    /* Apart: the split class is held, counted, one row. */
    gate_split_set(1);
    assert(gate_split_hold_at(155u, "stock_controller_changed", 1000));
    assert(gate_split.held == held + 1);
    assert(gate_split_next_row(row, sizeof(row)) && strstr(row, "reason=155 ") &&
           strstr(row, "why=stock_controller_changed ") && strstr(row, "tick=1000 ") &&
           strstr(row, "count=1 "));
    assert(!gate_split_next_row(row, sizeof(row)));
    /* The same reason within 600 steps: counted, no row; at 600 steps: a row again. */
    assert(gate_split_hold_at(155u, "stock_controller_changed", 1001));
    assert(gate_split_hold_at(155u, "stock_flight_drift", 1599));
    assert(!gate_split_next_row(row, sizeof(row)));
    assert(gate_split_hold_at(155u, "stock_controller_changed", 1600));
    assert(gate_split_next_row(row, sizeof(row)) && strstr(row, "tick=1600 ") && strstr(row, "count=4 "));
    /* Another reason has its own row. */
    assert(gate_split_hold_at(163u, "player_killed", 1601));
    assert(gate_split_next_row(row, sizeof(row)) && strstr(row, "reason=163 "));
    /* Local faults fire apart too: the same module's, a determinism module's, the transport's. */
    assert(!gate_split_hold_at(155u, "native_patch_lost", 1602));
    assert(!gate_split_hold_at(113u, "hook_lost", 1602));
    assert(!gate_split_hold_at(91u, "missing_record", 1602));
    assert(!gate_split_hold_at(130u, "map", 1602));
    assert(!gate_split_hold_at(8u, NULL, 1602));
    assert(!gate_split_hold_at(155u, NULL, 1602));
    assert(gate_split.held == held + 5 && !gate_split_next_row(row, sizeof(row)));
    assert(gate_split_status(row, sizeof(row)) && strstr(row, "apart=1 ") &&
           strstr(row, "last=163:player_killed:1601"));
    /* A stop (finish) or an arming resets the verdict: the next session starts in sync. */
    gate_split_reset();
    assert(!gate_split.apart && !gate_split.reasons);
    assert(!gate_split_hold_at(155u, "stock_controller_changed", 1700));
}
static void test_split_hold_pilot_held(void);
static void test_split_hold_pilot_more(void);
static void test_split_hold_pilot(void) {
    const int armed = pilot_armed, failed = pnat_failed, death = pdeath_failed;
    const unsigned mode = pnat_mode;
    const char *stage = pnat_stage, *fail_stage = pnat_fail_stage, *pstage = pilot_stage;
    const uint64_t issued = stats.issued, frame_tick = pilot_frame_tick;
    const LONG64 failures = pilot_failures;
    pilot_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    uirep_failed = pchair_failed = phelm_failed = ptele_failed = pfoot_failed = pres_failed = 0;
    pslot_failed = pdeath_failed = 0;
    stats.issued = 37068;
    test_split_hold_pilot_held();
    test_split_hold_pilot_more();
    pilot_armed = armed;
    pnat_failed = failed;
    pdeath_failed = death;
    pnat_mode = mode;
    pnat_stage = stage;
    pnat_fail_stage = fail_stage;
    pilot_stage = pstage;
    stats.issued = issued;
    pilot_frame_tick = frame_tick;
    pilot_failures = failures;
    pilot_live = 0;
}
/* The pilot family's refusal, part 1: the owner's stop 155, in sync and apart. */
static void test_split_hold_pilot_held(void) {
    char row[SPLIT_HOLD_ROW_BYTES];
    /* The owner's stop: 155 stock_controller_changed. In sync it fires: nothing changes. */
    gate_split_reset();
    pnat_failed = 1;
    pnat_stage = pilot_stage = "stock_controller_changed";
    pilot_failures = 1;
    assert(pilot_stop_reason() == 155u && !pilot_split_held());
    assert(pnat_failed && pilot_failures == 1 && pilot_stop_reason() == 155u);
    /* Apart: held; the latches and the counter cleared, the pass of the tick dropped (pilot_live 0). */
    gate_split_set(1);
    pilot_live = 1;
    assert(pilot_split_held());
    assert(!pnat_failed && !pilot_failures && !pilot_live && !strcmp(pilot_stage, "split_held"));
    pilot_frame_tick = 37067; /* the dropped pass set no pilot frame: the step's pilot firing is dropped */
    assert(pilot_split_skip());
    pilot_frame_tick = 37068;
    assert(!pilot_split_skip());
    assert(gate_split_next_row(row, sizeof(row)) && strstr(row, "reason=155 ") && strstr(row, "tick=37068 "));
}
/* The pilot family's refusal, part 2: a failure found outside the pass, a local fault, the inputs' own. */
static void test_split_hold_pilot_more(void) {
    char row[SPLIT_HOLD_ROW_BYTES];
    /* A failure found outside the pass (the guard: slot 1 killed on this PC only): 163, held apart. */
    pnat_failed = 1;
    pdeath_failed = 1;
    pnat_fail_stage = "player_killed";
    pnat_stage = "live";
    pilot_failures = 1;
    assert(pilot_stop_reason() == 163u && pilot_split_held());
    assert(!pnat_failed && !pdeath_failed && !pnat_fail_stage && !pilot_failures);
    /* A local fault of the same module apart: it fires (nothing cleared). */
    pnat_failed = 1;
    pnat_stage = pilot_stage = "native_patch_lost";
    pilot_failures = 1;
    assert(!pilot_split_held() && pnat_failed && pilot_failures == 1 && pilot_stop_reason() == 155u);
    /* The pilot inputs' own failure (91, a missing record) apart: it fires. */
    pnat_failed = 0;
    pilot_stage = "missing_record";
    assert(pilot_stop_reason() == 91u && !pilot_split_held() && pilot_failures == 1);
    /* Not armed: nothing to hold. */
    pilot_armed = 0;
    pnat_failed = 1;
    pnat_stage = "stock_controller_changed";
    assert(!pilot_split_held());
    pilot_armed = 1;
    gate_split_reset();
    while (gate_split_next_row(row, sizeof(row))) {
    }
}
static void test_split_hold(void) {
    test_split_hold_class();
    test_split_hold_pilot();
}
