/* Gravidar players, part: the scanned sectors (native_gate_gravidar_scanned), marked for gravidar_wide's zone
 * sort. */

/* The pass reads the zone groups only in its sector scan: for the players' entries and the turn's from the
 * cursor. Those are known at the sort; the other sectors keep X4's order, which nobody reads meanwhile. */
static int gscan_on;
static uint64_t gscan_steps, gscan_sorted, gscan_all;
static int gscan_marks(unsigned char *worker, unsigned count, unsigned char *marks) {
    uint64_t cursor = 0, own, others[GPLAY_MAX];
    unsigned sorted = 0;
    if (!gscan_on) {
        return 0;
    }
    if (!count || !ai_sched_armed || !ai_sched_admitted || !ai_sched_pending ||
        !(ai_sched_mask & AI_SCHED_GRAVIDAR) || worker != ai_sched_worker ||
        ai_sched_sample_tick != stats.issued || !ai_sched_slot ||
        (ai_sched_divisor != 10 && ai_sched_divisor != 20 && ai_sched_divisor != 40) ||
        !read_local((const void *)ai_sched_slot, &cursor, 8) || cursor != ai_sched_cursor) {
        ++gscan_all;
        return 0;
    }
    memset(marks, 0, count);
    /* Run's turn: an entry past the list is skipped. */
    for (uint64_t left = ai_sched_step(count); left; left--) {
        if (cursor < count) {
            marks[cursor] = 1;
        }
        cursor = cursor + 1 < count ? cursor + 1 : 0;
    }
    const unsigned n = gplay_installed ? gplay_indices(worker, others, &own, 0) : 0;
    memcpy(&own, worker + GPLAY_W_ENTRY, 8);
    if (own < count) {
        marks[own] = 1;
    }
    for (unsigned k = 0; k < n; k++) {
        if (others[k] < count) {
            marks[others[k]] = 1;
        }
    }
    for (unsigned i = 0; i < count; i++) {
        sorted += marks[i];
    }
    ++gscan_steps;
    gscan_sorted += sorted;
    return 1;
}
/* gate.gravidar_scanned(): the UI thread before the first admitted frame. */
static int gscan_arm(void) {
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread ||
        !hash_ok(X4P(GPLAY_RUN), GPLAY_RUN_SIZE, GPLAY_RUN_SHA)) {
        return 0;
    }
    gscan_on = 1;
    gwide_scan_marks = gscan_marks;
    return 1;
}
/* The tail of GRAVIDAR_OVERLAP. */
static int gscan_status(char *out, size_t capacity) {
    if (!gscan_on && !ai_sched_turn) {
        return 0;
    }
    status_row row = status_continue(out, capacity);
    status_key(&row, "scanned");
    status_append_u64(&row, gscan_steps);
    status_append_text(&row, "/");
    status_append_u64(&row, gscan_sorted);
    status_append_text(&row, "/");
    status_append_u64(&row, gscan_all);
    status_u64(&row, "turn", ai_sched_divisor);
    return status_end_or_negative(&row);
}
