/* Render midstep, part: presents and the adaptive rule (main thread), the RENDER_PRESENT row. */

/* ---- Presents and the adaptive rule (main thread) ---- */

static void rmid_interval_note(uint64_t us) {
    unsigned bin = (unsigned)(us / RMID_BIN_US);
    if (bin > RMID_BINS) {
        bin = RMID_BINS;
    }
    ++rmid_hist[bin];
    ++rmid_hist_win[bin];
    ++rmid_interval_n;
    ++rmid_interval_win_n;
    rmid_interval_sum_us += us;
    rmid_interval_win_sum_us += us;
    if (us > rmid_interval_max_us) {
        rmid_interval_max_us = us;
    }
    if (us > rmid_interval_win_max_us) {
        rmid_interval_win_max_us = us;
    }
}
static uint64_t rmid_last_mid_us; /* the last ended step's midstep MoveWorker cost (0: none) */
/* The end of a present: a step frame's FrameTick, a render-only frame's, a midstep's draw. */
static void rmid_present_mark(int kind) {
    if (kind < 0 || kind > 2) {
        return;
    }
    int64_t now = rf_qpc();
    AcquireSRWLockExclusive(&rmid_present_lock);
    ++rmid_presents[kind];
    ++rmid_win_frames;
    if (rmid_last_present) {
        rmid_interval_note(rf_us(now - rmid_last_present));
    }
    rmid_last_present = now;
    ReleaseSRWLockExclusive(&rmid_present_lock);
    if (wsm_armed) {
        const int is_step = kind == RMID_PRESENT_STEP;
        const int64_t step = gate_tick_hz ? rf_freq() / (int64_t)gate_tick_hz : 0;
        const int64_t from = is_step ? rmid_step_start : kind == RMID_PRESENT_MID ? rmid_present : 0;
        if (step > 0 && from > 0 && now >= from && now - from < step) {
            const int64_t was = wsm_lag(is_step);
            wsm_store_lag(is_step, was ? was + (now - from - was) / 8 : now - from);
        }
        if (is_step) {
            wsm_mark_step(now);
        }
    }
    rpace_present(kind == RMID_PRESENT_MID,
                  now); /* presentation/render/render_display.h: the drawn time this present shows */
    ppar_picture_presented(); /* X4MP_PICTURE: the prepared picture's packets received after a present (as Rust's) */
}
/* Adaptive: one step's own busy time (us): its period without the idle holds before the next FrameTick and
 * the midstep's MoveWorker cost; the last value and a moving mean (1/4). Main thread. */
static void rmid_busy_note(uint64_t period_us, uint64_t pace_us, uint64_t wait_us, uint64_t mid_us) {
    const uint64_t idle = pace_us + wait_us + mid_us, busy = period_us > idle ? period_us - idle : 0;
    const uint64_t was = (uint64_t)InterlockedCompareExchange64(&rmid_busy_mean_us, 0, 0);
    InterlockedExchange64(&rmid_busy_us, (LONG64)busy);
    InterlockedExchange64(&rmid_busy_mean_us, (LONG64)(was ? (3 * was + busy) / 4 : busy));
    ++rmid_busy_notes;
}
/* Adaptive: one step period into the last second's window (gate_tick_hz periods, at most RMID_RATE_MAX); its
 * mean published for the MoveWorker once the window has RMID_RATE_MIN periods. Main thread. */
static void rmid_window_note(uint64_t period_us, unsigned hz) {
    unsigned size = hz < RMID_RATE_MAX ? hz : RMID_RATE_MAX;
    if (!size) {
        return;
    }
    if (size != rmid_window_size) {
        rmid_window_n = rmid_window_at = 0;
        rmid_window_sum_us = 0;
        rmid_window_size = size;
    } /* the tick rate changed: anew */
    if (rmid_window_n == size) {
        rmid_window_sum_us -= rmid_window[rmid_window_at];
    } else {
        ++rmid_window_n;
    }
    rmid_window[rmid_window_at] = period_us;
    rmid_window_sum_us += period_us;
    rmid_window_at = (rmid_window_at + 1) % size;
    InterlockedExchange64(&rmid_window_mean_us,
                          rmid_window_n >= RMID_RATE_MIN ? (LONG64)(rmid_window_sum_us / rmid_window_n) : 0);
}
/* Adaptive (pure): 1 when the midstep frame is drawn, else 0 and *why: "behind" while the last second's mean
 * step period is more than RMID_BEHIND_PCT slower than the tick's rate, "budget" when the last step's busy
 * time alone is over RMID_STALL_PCT of the tick (a stall step). No tick or no data: 1. */
static int rmid_fits(uint64_t busy_us, uint64_t tick_us, uint64_t window_mean_us, const char **why) {
    if (!tick_us) {
        return 1;
    }
    if (window_mean_us && window_mean_us * (100 - RMID_BEHIND_PCT) > tick_us * 100) {
        *why = "behind";
        return 0;
    }
    if (busy_us * 100 > tick_us * RMID_STALL_PCT) {
        *why = "budget";
        return 0;
    }
    return 1;
}
/* The same with the pacing (render_frames.h; pure). 'classic': rmid_fits. 'even': while the session is
 * behind, a PC that is not the one holding it back still draws the midstep when its own work, the midstep's
 * cost and RMID_MARGIN_US fit within RMID_SLACK_PCT of the session's step period ("slack"). 'frames': drawn
 * while behind whatever the cost. 'front': 'even', and the window in front draws it on the slow PC too,
 * within RMID_FRONT_PCT. */
static int rmid_fits_paced(uint64_t busy_us, uint64_t tick_us, uint64_t window_mean_us, uint64_t mid_us,
                           int pacing, const char **why) {
    if (pacing == RF_PACING_CLASSIC || !tick_us) {
        return rmid_fits(busy_us, tick_us, window_mean_us, why);
    }
    const int behind = window_mean_us && window_mean_us * (100 - RMID_BEHIND_PCT) > tick_us * 100;
    if (!behind) {
        return rmid_fits(busy_us, tick_us, window_mean_us, why);
    }
    if (pacing == RF_PACING_FRAMES) {
        if (busy_us > tick_us * RF_PERIOD_TICKS) {
            *why = "budget";
            return 0;
        }
        *why = "frames";
        return 1;
    }
    const uint64_t cost = mid_us ? mid_us : RMID_COST_US;
    if (busy_us && (busy_us + cost + RMID_MARGIN_US) * 100 <= window_mean_us * RMID_SLACK_PCT) {
        *why = "slack";
        return 1;
    }
    if (pacing == RF_PACING_FRONT && busy_us && busy_us <= tick_us * RF_PERIOD_TICKS &&
        cost * 100 <= window_mean_us * RMID_FRONT_PCT) {
        *why = "front";
        return 1;
    }
    *why = "behind";
    return 0;
}
/* The pacing a window's midstep goes by (pure): with 'front', a window that is not in front draws no midstep
 * while the session is behind ('classic's rule): nobody sees it. Every other pacing as it is. */
static int rmid_pacing_for(int pacing, int focused) {
    return pacing == RF_PACING_FRONT && !focused ? RF_PACING_CLASSIC : pacing;
}
/* The display clock's unit (rdisp_unit) after one more step period: a moving mean (1/4), never under the
 * tick. */
static int64_t rmid_unit_next(int64_t was, int64_t period, int64_t tick) {
    if (tick <= 0 || period <= 0) {
        return was;
    }
    if (period < tick) {
        period = tick;
    }
    return was > 0 ? (3 * was + period) / 4 : period;
}
/* The step's FrameTick is about to run (main thread, gate_step, after the pace hold). */
static void rmid_step_begin(int64_t at) {
    rmid_step_start = at;
    const unsigned phases = rmid_phases(),
                   ended = (unsigned)(rmid_step_index % phases); /* the phase of the step that ends here */
    ++rmid_step_index;
    AcquireSRWLockExclusive(&rmid_present_lock);
    ++rmid_win_steps;
    ReleaseSRWLockExclusive(&rmid_present_lock);
    const uint64_t mid_us =
            (uint64_t)InterlockedExchange64(&rmid_step_mid_us, 0); /* the last step's midstep (0: none) */
    rmid_last_mid_us = mid_us; /* the dynamic rate's load (core/tick_rate.h trate_load_note) */
    if (rmid_last_step_start) {
        const int64_t period = at - rmid_last_step_start;
        uint64_t us = rf_us(period);
        rmid_step_period_sum_us += us;
        ++rmid_step_period_n;
        if (us > rmid_step_period_max_us) {
            rmid_step_period_max_us = us;
        }
        /* a stall (a pause, a load, a join) is not a period: up to twice the tick */
        const int64_t tick = gate_tick_hz ? rf_freq() / (int64_t)gate_tick_hz : 0,
                      was = InterlockedCompareExchange64(&rmid_period, 0, 0);
        if (tick > 0 && period > 0 &&
            period < (rf_pacing == RF_PACING_CLASSIC ? 2 : RF_PERIOD_TICKS) * tick) {
            InterlockedExchange64(&rmid_period, was ? (15 * was + period) / 16 : period);
            if (phases > 1) {
                rmid_period_ph[ended] =
                        rmid_period_ph[ended] ? (3 * rmid_period_ph[ended] + period) / 4 : period;
                rmid_unit_ph[ended] = rmid_unit_next(rmid_unit_ph[ended], period, tick);
            } else {
                InterlockedExchange64(
                        &rmid_unit,
                        rmid_unit_next(InterlockedCompareExchange64(&rmid_unit, 0, 0), period, tick));
            }
            /* adaptive: the last second's step rate, and the last step's own work without the idle holds */
            rmid_window_note(us, gate_tick_hz);
            rmid_busy_note(us, gate_pace_us, ft_wait, mid_us);
        }
    }
    if (phases > 1) { /* the step that begins: its own phase; the gap after it: the next one */
        const unsigned now = (unsigned)(rmid_step_index % phases),
                       next = (unsigned)((rmid_step_index + 1) % phases);
        if (rmid_unit_ph[now] > 0) {
            InterlockedExchange64(&rmid_unit, rmid_unit_ph[now]);
        }
        InterlockedExchange64(&rmid_period_cur, rmid_period_ph[now]);
        InterlockedExchange64(&rmid_unit_gap, rmid_unit_ph[next]);
    } else {
        InterlockedExchange64(&rmid_period_cur, 0);
        InterlockedExchange64(&rmid_unit_gap, 0);
    }
    rmid_last_step_start = at;
}
static uint64_t rmid_percentile(const uint64_t *hist, uint64_t n, unsigned per_mille) {
    if (!n) {
        return 0;
    }
    uint64_t want = (n * per_mille + 999) / 1000, seen = 0;
    for (unsigned i = 0; i <= RMID_BINS; i++) {
        seen += hist[i];
        if (seen >= want) {
            return (uint64_t)(i + 1) * RMID_BIN_US;
        }
    }
    return (uint64_t)(RMID_BINS + 1) * RMID_BIN_US;
}
/* Since the last call (win_) and since the start; the window resets. */
static int rmid_present_status(char *out, size_t capacity) {
    AcquireSRWLockExclusive(&rmid_present_lock);
    const uint64_t steps = rf_steps ? rf_steps : rmid_step_period_n + 1;
    status_row row = status_begin(out, capacity);
    status_u64(&row, "steps", steps);
    status_key(&row, "presents");
    status_append_u64(&row, rmid_presents[0]);
    status_append_text(&row, "/");
    status_append_u64(&row, rmid_presents[1]);
    status_append_text(&row, "/");
    status_append_u64(&row, rmid_presents[2]);
    status_u64(&row, "per_step_x100",
               steps ? (rmid_presents[0] + rmid_presents[1] + rmid_presents[2]) * 100 / steps : 0);
    status_u64(&row, "p50_us", rmid_percentile(rmid_hist, rmid_interval_n, 500));
    status_u64(&row, "p90_us", rmid_percentile(rmid_hist, rmid_interval_n, 900));
    status_u64(&row, "p99_us", rmid_percentile(rmid_hist, rmid_interval_n, 990));
    status_u64(&row, "max_us", rmid_interval_max_us);
    status_u64(&row, "mean_us", rmid_interval_n ? rmid_interval_sum_us / rmid_interval_n : 0);
    status_u64(&row, "win_n", rmid_interval_win_n);
    status_u64(&row, "win_per_step_x100", rmid_win_steps ? rmid_win_frames * 100 / rmid_win_steps : 0);
    status_u64(&row, "win_p50_us", rmid_percentile(rmid_hist_win, rmid_interval_win_n, 500));
    status_u64(&row, "win_p90_us", rmid_percentile(rmid_hist_win, rmid_interval_win_n, 900));
    status_u64(&row, "win_p99_us", rmid_percentile(rmid_hist_win, rmid_interval_win_n, 990));
    status_u64(&row, "win_max_us", rmid_interval_win_max_us);
    status_u64(&row, "win_mean_us", rmid_interval_win_n ? rmid_interval_win_sum_us / rmid_interval_win_n : 0);
    status_u64(&row, "step_mean_us", rmid_step_period_n ? rmid_step_period_sum_us / rmid_step_period_n : 0);
    status_u64(&row, "step_max_us", rmid_step_period_max_us);
    memset(rmid_hist_win, 0, sizeof(rmid_hist_win));
    rmid_interval_win_n = rmid_interval_win_sum_us = rmid_interval_win_max_us = 0;
    rmid_win_steps = rmid_win_frames = 0;
    ReleaseSRWLockExclusive(&rmid_present_lock);
    return status_end(&row);
}
