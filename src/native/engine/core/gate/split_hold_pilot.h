/* Gate, part: the pilot family's refusal when its stop is held out of sync (core/gate/split_hold.h);
 * both builds, after every piloting module: each module's latch and first why are in reach. */

/* The step whose pilot pass was dropped here (pilot_split_held): its pilot firing is dropped too (no pilot
 * frame of that step: pfire's own check would stop with 'frame'). */
static uint64_t pilot_split_tick;
static __attribute__((unused)) int pilot_split_dropped(uint64_t tick) {
    return tick && pilot_split_tick == tick && pilot_frame_tick != tick;
}
/* No pass comes to `tick` any more: it is not after the last step that was dropped here in this session. */
static __attribute__((unused)) int pilot_split_passed(uint64_t tick) {
    return gate_split.dropped && tick <= pilot_split_tick;
}
static __attribute__((unused)) int pilot_split_skip(void) {
    return pilot_split_dropped(stats.issued);
}
/* The why of the pilot failure latched now: the module's (a pass's stage, or one found outside the pass),
 * else the pilot inputs' own stage (91: a missing record, an install: never held). */
static __attribute__((unused)) const char *pilot_failure_why(void) {
    return !pnat_failed ? pilot_stage : pnat_fail_stage ? pnat_fail_stage : pnat_stage;
}
/* A pilot failure in a game known out of sync: held when its why is a world-state mismatch. The refusal: this
 * tick's pass is dropped on this PC (pilot_live stays 0: no slot's input applies here this tick, X4's local
 * state is kept), every latch and first why is cleared so the next tick checks again from nothing; 1. Else
 * nothing changes and the stop fires: 0. */
static __attribute__((unused)) int pilot_split_held(void) {
    if (!pilot_armed || !gate_split_hold(pilot_stop_reason(), pilot_failure_why())) {
        return 0;
    }
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    uirep_failed = 0;
    pchair_failed = 0;
    phelm_failed = 0;
    ptele_failed = 0;
    pfoot_failed = 0;
    pres_failed = 0;
    pslot_failed = 0;
    pdeath_failed = 0;
    pfbody_failed = 0;
    pfslot_failed = 0;
    uirep_why = "-";
    pres_why = "-";
    pslot_why = "-";
    pdeath_why = "-";
    ptele_why = "-";
    phelm_why = "-";
    pchair_why = "-";
    pfbody_why = "-";
    pfslot_why = "-";
    InterlockedExchange(&pstk_replay_phase, 0);
    InterlockedExchange(&pilot_live, 0);
    InterlockedExchange64(&pilot_failures, 0);
    pilot_split_tick = stats.issued;
    InterlockedExchange(&gate_split.dropped, 1); /* no ledger from here on: pilot_early.h pearly_ledger_at */
    pnat_stage = "split_held";
    pilot_stage = "split_held";
    return 1;
}
