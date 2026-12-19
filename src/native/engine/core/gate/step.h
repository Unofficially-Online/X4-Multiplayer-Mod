/* Gate, part: the step: gate_step, an admitted step from the permit on. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (steps_run) */
/* An admitted step from the permit on: the pace hold, FrameTick with dt = 1/hz, the timing. */
static void gate_step(tick_fn original, void *frame, unsigned char loading, LARGE_INTEGER ft_begin) {
    LARGE_INTEGER ft_permit, ft_end;
    QueryPerformanceCounter(&ft_permit);
    ft_wait = ft_us(ft_begin, ft_permit);
    /* Paced to real time after the report left; a hot joiner catching up runs unpaced. */
    if (stats.active) {
        if (join_catching_up()) {
            gate_pace.origin = 0;
        } else {
            gate_pace_debt_note(stats.issued);
            gate_pace_wait();
        }
    }
    /* A rate entry for this step switches now: after the old rate's last hold, before any read of it. */
    if (stats.active && trate_armed) {
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        unsigned reason = trate_step(stats.issued, f.QuadPart);
        if (reason) {
            finish(reason);
            gate_original_once(original, frame, loading);
            return;
        }
        trate_count();
        if (trate_test_due(stats.issued)) { /* native_gate_tick_test_load: busy time on the main thread */
            LARGE_INTEGER a, b;
            QueryPerformanceCounter(&a);
            do {
                YieldProcessor();
                QueryPerformanceCounter(&b);
            } while ((b.QuadPart - a.QuadPart) * 1000 < (int64_t)trate_test_ms * f.QuadPart);
            ++trate_test_steps;
        }
    }
    QueryPerformanceCounter(&ft_permit);
    itime_start(); /* players/input/input_times.h */
    if (rf_fps) {
        rf_last_start = ft_permit.QuadPart;
    }
    rmid_step_begin(ft_permit.QuadPart);
    if (stats.active && trate_armed && !join_catching_up()) {
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        trate_load_note(ft_permit.QuadPart, f.QuadPart, gate_pace_us + ft_wait + rmid_last_mid_us);
        char load[176];
        int n = trate_load_report(load, sizeof(load), ft_permit.QuadPart, f.QuadPart, secret, stats.slot,
                                  stats.issued, gate_rate_frame_us());
        if (n > 0) {
            gate_wire_send(load, (size_t)n);
        }
    }
    gsw_tick(); /* gate_sweep.h: crossings no step touched, handed to X4 at the step's start */
    fpres_tick(); /* faction_present.h: the player character's owner is X4's at every step (checked) */
    InterlockedExchange64(&scw_frame_qpc, ft_permit.QuadPart);
    InterlockedExchange(&scw_frame_open, 1); /* determinism/flight/spline_phase.h */
    if (stats.active) {
        seta_step(stats.issued); /* the speed of this step, before its FrameTick (session/seta.h) */
    }
    if (stats.active) {
        park_step(stats.issued, rf_fps || rmid_armed); /* a parked host: this step's picture or none */
    }
    gate_original_once(original, frame, loading);
    rmid_present_mark(RMID_PRESENT_STEP);
    InterlockedExchange(&scw_frame_open, 0);
    QueryPerformanceCounter(&ft_end);
    ft_frame = ft_us(ft_permit, ft_end);
    ft_sum_wait += ft_wait;
    ft_sum_frame += ft_frame;
    ++ft_frames;
    ft_last_end = (uint64_t)ft_end.QuadPart;
}
#endif
