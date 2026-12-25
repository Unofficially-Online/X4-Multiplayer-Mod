/* Gate timing: where each frame's wall time went, for gate.frame_timing().
 * Splits a frame into the wait for the relay's permit, X4's FrameTick and the time outside the gate.
 * Use it to find whether a slow session waits on the network, the simulation or the UI.
 * Always on: the counters cost one performance-counter read per part.
 * Limits: wall-clock only; the read counter is approximate under contention.
 * History: docs/native/history/gate_timing.md */

#ifndef X4MP_RUST_GATE_TIMING /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   ft_us(a, b)                      microseconds between two counter values (gate, adaptive, wire crypto)
 *   frame_timing_status(out, size)   the FRAME_TIMING row: gate.frame_timing(), tests
 * Needs LARGE_INTEGER and QueryPerformanceFrequency (Windows, or the Linux gate's platform header), and
 * above this file: core/tick.h's gate_pace_* and core/gate.c's hash_* counters. */

#include "core/gate_timing/c_shared.h"

/* ---- Clock helpers ---- */

static uint64_t ft_us(LARGE_INTEGER a, LARGE_INTEGER b) {
    static LARGE_INTEGER f;
    if (!f.QuadPart) {
        QueryPerformanceFrequency(&f);
    }
    return f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
}
static uint64_t ft_us_count(int64_t count) {
    static LARGE_INTEGER f;
    if (!f.QuadPart) {
        QueryPerformanceFrequency(&f);
    }
    return f.QuadPart && count > 0 ? (uint64_t)(count * 1000000 / f.QuadPart) : 0;
}

/* ---- Status row ---- */

static int frame_timing_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "frames=%llu wait_us=%llu frame_us=%llu outside_us=%llu sum_wait_us=%llu sum_frame_us=%llu sum_outside_us=%llu"
            " pre_us=%llu created_us=%llu join_us=%llu sum_pre_us=%llu reads=%llu pace_us=%llu sum_pace_us=%llu pace_slips=%llu pace_slipped_us=%llu pace_rebases=%llu sim_us=%llu"
            " checks_us=%llu capture_us=%llu sum_checks_us=%llu sum_capture_us=%llu"
            " hash_calls=%lld hash_kept=%lld hash_hashed=%lld hash_full=%lld",
            (unsigned long long)ft_frames, (unsigned long long)ft_wait, (unsigned long long)ft_frame,
            (unsigned long long)ft_outside, (unsigned long long)ft_sum_wait, (unsigned long long)ft_sum_frame,
            (unsigned long long)ft_sum_outside, (unsigned long long)ft_pre, (unsigned long long)ft_created,
            (unsigned long long)ft_join, (unsigned long long)ft_sum_pre, (unsigned long long)ft_reads,
            (unsigned long long)gate_pace_us, (unsigned long long)gate_pace_sum_us,
            (unsigned long long)gate_pace.slips, (unsigned long long)ft_us_count(gate_pace.slipped),
            (unsigned long long)gate_pace.rebases, (unsigned long long)gate_sim_us,
            (unsigned long long)ft_checks, (unsigned long long)ft_capture, (unsigned long long)ft_sum_checks,
            (unsigned long long)ft_sum_capture, (long long)hash_calls, (long long)hash_kept_hits,
            (long long)hash_hashed, (long long)hash_kept_full);
    if (n > 0 && (size_t)n < capacity && (pin_stride_full || pin_stride)) { /* cut 3's tail, once it ran */
        const int tail = snprintf(out + n, capacity - (size_t)n,
                                  " pin_stride=%u pin_full=%lld pin_skipped=%lld pin_gap=%lld", pin_stride,
                                  (long long)pin_stride_full, (long long)pin_stride_skipped,
                                  (long long)pin_stride_gap);
        n = tail > 0 ? n + tail : -1;
    }
    if (n > 0 && (size_t)n < capacity && check_split.setting) { /* cut 4's tail (check_split.h), once set */
        const int tail = snprintf(out + n, capacity - (size_t)n,
                                  " check_stride=%u check_mode=%d check_full=%lld check_work=%lld"
                                  " check_skippable=%lld check_late=%lld",
                                  check_split.setting, check_split.mode, (long long)check_split.full,
                                  (long long)check_split.work, (long long)check_split.skippable,
                                  (long long)check_split.late);
        n = tail > 0 ? n + tail : -1;
    }
    if (n > 0 && (size_t)n < capacity && owned_turns.mode) { /* the sites' turns (owned_turns.h), once set */
        const int tail = snprintf(out + n, capacity - (size_t)n,
                                  " sites_mode=%u sites_full=%lld sites_state=%lld sites_forced=%lld"
                                  " sites_late=%lld sites_full_us=%lld",
                                  owned_turns.mode, (long long)owned_turns.full, (long long)owned_turns.state,
                                  (long long)owned_turns.forced, (long long)owned_turns.late,
                                  (long long)ft_us_count(owned_turns.full_count));
        n = tail > 0 ? n + tail : -1;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "core/gate_timing/rust_check.h"
#endif
#else
#include "core/gate_timing/rust.h"
#endif
