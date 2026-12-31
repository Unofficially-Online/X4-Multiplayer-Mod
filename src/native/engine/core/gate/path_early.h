/* X4MP_PATH_EARLY (Rust perf/pipe_path/early): the next step's pathing pass, released right behind the probe's
 * step and joined right before X4's job engine, both in the same step (part of core/gate/frame.h, C only). The two
 * halves do what path_release does around its release, in its order; what belongs to the head of a step and not to
 * the pass (the pilots' inputs, the virtual players, the cutscene clock, the snapshot) stays there. The frame
 * thread's random word is the pass's own at both places and comes back after each. */

/* The step may start one: serial pathing in an admitted step, the radar pass at its place beside the pass, no joiner's
 * save at the step's end. */
static __attribute__((unused)) int path_early_step(void) {
    return stats.active && GetCurrentThreadId() == ui_thread && (path_options & 1) &&
           !(boot_mode && boot_phase < 3) && !InterlockedCompareExchange(&rf_frame_open, 0, 0) &&
           !InterlockedCompareExchange(&path_pass_open, 0, 0) && !join_saves_after(stats.issued) &&
           !(gravidar_installed &&
             (gravidar_pending ||
              !GRAVIDAR_OVERLAP_AT_PASS(InterlockedCompareExchange(&gravidar_overlap, 0, 0))));
}
/* The frame thread's random word (NULL: it has no X4 block). */
static uint64_t *path_early_word(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots && slots[0] ? (uint64_t *)((unsigned char *)slots[0] + 0x318) : NULL;
}
/* The work before the release; 0: refused, the gate stopped and the pass is not released. */
static int path_early_before(unsigned char *manager) {
    if (ai_sched_armed && !ai_sched_frame()) {
        InterlockedIncrement64(&ai_sched_failures);
        finish(84);
        return 0;
    }
    gravidar_publish_fn publish = (ai_sched_mask & AI_SCHED_ORDER)
                                          ? ai_sched_publish
                                          : (gravidar_publish_fn)(X4P(GRAVIDAR_PUBLISH));
    if (gwide_mode == GWIDE_MODE_SORT) {
        gwide_inner = publish;
        publish = gwide_publish;
    }
    const LONG grav_mode =
            gravidar_installed ? InterlockedCompareExchange(&gravidar_overlap, 0, 0) : GRAVIDAR_OVERLAP_OFF;
    if ((path_det_mask & PATH_DET_BUDGET_BIT) && !path_det_budget_frame(manager)) {
        InterlockedIncrement64(&path_det_failures);
        finish(79);
        return 0;
    }
    if (InterlockedCompareExchange(&tsnap_active, 0, 0) && !tsnap_before_release(manager)) {
        InterlockedIncrement64(&tsnap_failures);
        finish(89);
        return 0;
    }
    if (!tz_before_release()) {
        InterlockedIncrement64(&tz_failures);
        finish(TZ_STOP_REASON);
        return 0;
    }
    const int first = InterlockedCompareExchange(&gravidar_first, 0, 0) && GRAVIDAR_OVERLAP_AT_PASS(grav_mode);
    if (first &&
        !gravidar_pass_kick(grav_mode, publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
        return 0;
    }
    if (!scw_phase_drain(0)) {
        gravidar_hold_end();
        finish(SCW_STOP_REASON);
        return 0;
    }
    if (!first && GRAVIDAR_OVERLAP_AT_PASS(grav_mode) &&
        !gravidar_pass_kick(grav_mode, publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
        return 0;
    }
    pstamp_before_release();
    return 1;
}
/* Released: 1; refused: 0, the gate stopped (its stop found nothing running, the pathing thread still waits). */
static __attribute__((unused)) int path_early_go(unsigned char *manager) {
    uint64_t *word = path_early_word();
    if (!word) {
        finish(25);
        return 0;
    }
    const uint64_t saved = *word;
    *word = lockstep_seed(0x5041544845524c59ULL /* "PATHERLY" */, stats.issued, 0, 0, 0, 0);
    tz_view_latest = 1;
    int ready = path_early_before(manager);
    *word = saved;
    if (!ready || !stats.active) {
        tz_view_latest = 0;
        return 0;
    }
    InterlockedExchange(&path_pass_open, 1);
    ppar_pipe_before(); /* this pass's commands and posts are kept */
    if (!ReleaseSemaphore(*(HANDLE *)(manager + 0x18), 1, NULL)) {
        gravidar_hold_end();
        InterlockedExchange(&path_pass_open, 0);
        tz_view_latest = 0;
        finish(22);
        return 0;
    }
    return 1;
}
/* The radar's search that went out with the pass, waited for; its settling stays behind the pass's join. 0: the gate
 * stopped. */
static __attribute__((unused)) int path_early_radar(void) {
    if (!gravidar_installed || !gravidar_pending ||
        gravidar_wait(*(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        return 1;
    }
    InterlockedIncrement64(&gravidar_failures);
    finish(62);
    return 0;
}
/* The pass waited for, its token put back for X4's own join, then the work after a join as path_release has it. 1:
 * done; 0: the gate stopped. */
static __attribute__((unused)) int path_early_end(unsigned char *manager) {
    HANDLE done = *(HANDLE *)(manager + 0x10);
    LARGE_INTEGER post_at[TRAVEL_POST_PARTS + 1];
    uint64_t *word = path_early_word();
    const uint64_t saved = word ? *word : 0;
    if (word) {
        *word = lockstep_seed(0x5041544845524c59ULL, stats.issued, 1, 0, 0, 0);
    }
    DWORD waited = pstamp_wait(manager, X4P(PATH_DET_NAV_VTABLE), done, STEP_WAIT_MS(5000));
    gravidar_hold_end();
    int joined = path_join_token(done, waited);
    if (joined) {
        ppar_pipe_joined(); /* the kept posts, orders and commands */
        if ((path_det_mask & PATH_DET_REFRESH_BIT) && stats.active) {
            pstamp_joined(manager, X4P(PATH_DET_NAV_VTABLE));
        }
        path_join_radar(gravidar_installed ? InterlockedCompareExchange(&gravidar_overlap, 0, 0)
                                           : GRAVIDAR_OVERLAP_OFF);
        QueryPerformanceCounter(&post_at[0]);
        path_join_post(manager, 1, post_at);
    }
    tz_view_latest = 0;
    if (word) {
        *word = saved;
    }
    return joined && stats.active;
}
