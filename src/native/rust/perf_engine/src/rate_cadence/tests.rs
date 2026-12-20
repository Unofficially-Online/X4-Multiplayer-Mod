//! Pure-`core` unit tests for `perf/rate_cadence`: 60 Hz step budget selection with hysteresis,
//! RTT-decoupled input delay `k` at 30 Hz vs 60 Hz, and exact game-time cadence invariance.
use super::mode_of;
use super::pacing::{
    Cadence60Controller, DEFAULT_MAX_HZ, DEFAULT_MIN_HZ, DOWN_CONFIRM_60HZ, GameTimeCadence, KMAX_60HZ,
    KMAX_BASE, LADDER_60HZ, ModCadenceSet, REBOUND_CONFIRM_60HZ, RatePacer, STEP_BUDGET_60HZ_US,
    UP_CONFIRM_60HZ, UP_CONFIRM_WINDOWS, WARMUP_EPOCHS_60HZ, accumulated_step_time, apply_hysteresis,
    compute_input_delay_k, compute_k_60hz, compute_target_hz, dt_for_hz, keep_frames_for_hz, kmax_for_hz,
    ladder_60hz_target, rolling_median_u64, room_frames_for_hz, step_time_drift, verify_step_time_invariance,
};

/// 60 Hz step budget selection picks 60 Hz with headroom and steps down smoothly when p90 exceeds budget.
#[test]
fn target_hz_selects_60hz_with_headroom_and_respects_bounds() {
    assert_eq!(STEP_BUDGET_60HZ_US, 16_666);
    // Fast desktop well under 60 Hz headroom (14_666 us) achieves full 60 Hz.
    assert_eq!(compute_target_hz(11_500, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 60);
    assert_eq!(compute_target_hz(14_500, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 60);
    // Sitting right on 16.67 ms has no safety headroom, so it steps down cleanly instead of stalling.
    assert_eq!(compute_target_hz(16_000, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 55);
    assert_eq!(compute_target_hz(STEP_BUDGET_60HZ_US, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 50);
    // Busy save at 25 ms p90 targets 35 Hz; very slow save clamps to min_hz.
    assert_eq!(compute_target_hz(25_000, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 35);
    assert_eq!(compute_target_hz(90_000, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), DEFAULT_MIN_HZ);
    assert_eq!(compute_target_hz(0, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), DEFAULT_MAX_HZ);
}

/// Hysteresis band and `RatePacer` prevent oscillation under small p90 jitter around the 60 Hz boundary.
#[test]
fn hysteresis_prevents_oscillation_under_jitter() {
    // At 60 Hz, down threshold is 15_332 us; jitter between 14_200 us and 15_200 us stays locked at 60 Hz.
    for &sample in &[14_200u64, 15_200, 14_500, 15_100, 14_900] {
        assert_eq!(apply_hysteresis(60, sample, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ), 60);
    }
    // Load spike drops immediately, then requires UP_CONFIRM_WINDOWS consecutive calm windows to step back up.
    let mut pacer = RatePacer::new(60, DEFAULT_MIN_HZ, DEFAULT_MAX_HZ);
    assert_eq!(pacer.observe(18_000), 45);
    // Borderline sample in deadband does not thrash up or down.
    assert_eq!(pacer.observe(18_200), 45);
    // Sustained fast steps climb one ladder rung per UP_CONFIRM_WINDOWS confirmations.
    for _ in 0..(UP_CONFIRM_WINDOWS - 1) {
        assert_eq!(pacer.observe(12_000), 45);
    }
    assert_eq!(pacer.observe(12_000), 50);
}

/// Input delay `k` scales cleanly with `tick_hz` for the same RTT without forcing tick rate below 50 Hz.
#[test]
fn rtt_decoupled_k_at_30hz_vs_60hz() {
    // 150 ms RTT: ceil(150 * 30 / 1000) + 1 = 6 steps at 30 Hz; ceil(150 * 60 / 1000) + 1 = 10 steps at 60 Hz.
    assert_eq!(compute_input_delay_k(150, 30, 2, 24), 6);
    assert_eq!(compute_input_delay_k(150, 60, 2, 24), 10);
    // 40 ms LAN RTT: ceil(40 * 30 / 1000) + 1 = 3; ceil(40 * 60 / 1000) + 1 = 4.
    assert_eq!(compute_input_delay_k(40, 30, 2, 24), 3);
    assert_eq!(compute_input_delay_k(40, 60, 2, 24), 4);
    // Low RTT respects floor_steps; extreme RTT respects cap_steps.
    assert_eq!(compute_input_delay_k(0, 60, 2, 24), 2);
    assert_eq!(compute_input_delay_k(1000, 60, 2, 24), 24);
}

/// Game-time cadences fire the exact same number of times over 120 simulated seconds at 30 Hz and 60 Hz.
#[test]
fn game_time_cadence_is_invariant_between_30hz_and_60hz() {
    let mut set_30 = ModCadenceSet::new();
    let mut set_60 = ModCadenceSet::new();
    let mut total_30 = 0u64;
    let mut total_60 = 0u64;

    // Simulate 120 seconds with accumulated dt (worst case for IEEE-754 rounding drift).
    let mut t30 = 0.0f64;
    for _ in 0..(120 * 30) {
        t30 += 1.0 / 30.0;
        total_30 += set_30.poll_all(t30).count();
    }
    let mut t60 = 0.0f64;
    for _ in 0..(120 * 60) {
        t60 += 1.0 / 60.0;
        total_60 += set_60.poll_all(t60).count();
    }

    assert_eq!(set_30.census.fire_count(), 240);
    assert_eq!(set_60.census.fire_count(), 240);
    assert_eq!(set_30.status_row.fire_count(), 120);
    assert_eq!(set_60.status_row.fire_count(), 120);
    assert_eq!(set_30.autosave_check.fire_count(), 24);
    assert_eq!(set_60.autosave_check.fire_count(), 24);
    assert_eq!(total_30, total_60);

    // Large game-time jump triggers once without a catch-up storm.
    let mut single = GameTimeCadence::new(1.0);
    assert!(single.poll(10.5));
    assert_eq!(single.fire_count(), 1);
    assert!(!single.poll(10.6));
    assert!(single.poll(11.0));
    assert_eq!(single.fire_count(), 2);
}

/// Switch `X4MP_RATE_60HZ` defaults to off (0) when unset or invalid.
#[test]
fn switch_defaults_off() {
    assert_eq!(mode_of(0, 0, 1, 0), 0);
    assert_eq!(mode_of(1, b'0', 1, 0), 0);
    assert_eq!(mode_of(1, b'1', 1, 0), 1);
    assert_eq!(mode_of(1, b'2', 1, 0), 0);
    assert_eq!(mode_of(2, b'1', 1, 0), 0);
}

/// 60 Hz mode scales `kmax` cleanly up to 12 above 40 Hz while keeping LAN `k` small (`1..4`).
#[test]
fn kmax_scaling_and_exact_k_in_60hz_mode() {
    // Default mode (rate_60hz=false) never exceeds base kmax=8.
    for &hz in &LADDER_60HZ {
        assert_eq!(kmax_for_hz(hz, KMAX_BASE, false), KMAX_BASE);
    }
    // 60 Hz mode stays at 8 for <= 40 Hz and scales cleanly 9, 10, 11, 12 above 40 Hz.
    assert_eq!(kmax_for_hz(20, KMAX_BASE, true), 8);
    assert_eq!(kmax_for_hz(30, KMAX_BASE, true), 8);
    assert_eq!(kmax_for_hz(40, KMAX_BASE, true), 8);
    assert_eq!(kmax_for_hz(45, KMAX_BASE, true), 9);
    assert_eq!(kmax_for_hz(50, KMAX_BASE, true), 10);
    assert_eq!(kmax_for_hz(55, KMAX_BASE, true), 11);
    assert_eq!(kmax_for_hz(60, KMAX_BASE, true), KMAX_60HZ);

    // 150 ms RTT: eliminates the 50 Hz ceiling (k=10 <= 12 at 60 Hz).
    assert_eq!(compute_k_60hz(150, 30, 1, KMAX_BASE, true), 6);
    assert_eq!(compute_k_60hz(150, 40, 1, KMAX_BASE, true), 7);
    assert_eq!(compute_k_60hz(150, 45, 1, KMAX_BASE, true), 8);
    assert_eq!(compute_k_60hz(150, 50, 1, KMAX_BASE, true), 9);
    assert_eq!(compute_k_60hz(150, 60, 1, KMAX_BASE, true), 10);

    // Low-latency LAN keeps k small (1..4) even at 60 Hz.
    assert_eq!(compute_k_60hz(0, 60, 1, KMAX_BASE, true), 1);
    assert_eq!(compute_k_60hz(10, 60, 1, KMAX_BASE, true), 2);
    assert_eq!(compute_k_60hz(20, 60, 1, KMAX_BASE, true), 3);
    assert_eq!(compute_k_60hz(40, 60, 1, KMAX_BASE, true), 4);
    // Extreme RTT clamps to kmax=12 in 60 Hz mode (vs 8 in default mode).
    assert_eq!(compute_k_60hz(500, 60, 1, KMAX_BASE, true), KMAX_60HZ);
    assert_eq!(compute_k_60hz(500, 60, 1, KMAX_BASE, false), KMAX_BASE);
}

/// 60 Hz ladder controller climbs to 60 Hz at 150 ms RTT with zero frame reserve >= 45 Hz and asymmetric hysteresis.
#[test]
fn cadence60_ladder_hysteresis_and_zero_frame_reserve() {
    assert_eq!(LADDER_60HZ, [20, 25, 30, 40, 45, 50, 60]);
    assert_eq!(ladder_60hz_target(14_000, 20, 60), 60);
    assert_eq!(ladder_60hz_target(16_000, 20, 60), 50);
    assert_eq!(ladder_60hz_target(20_000, 20, 60), 40);

    // Zero extra render-frame reserve at >= 45 Hz in 60 Hz mode even when scale=1.0.
    assert_eq!(keep_frames_for_hz(45, 1.0, true), 0.0);
    assert_eq!(room_frames_for_hz(45, 1.0, true), 0.0);
    assert_eq!(keep_frames_for_hz(60, 1.0, true), 0.0);
    assert_eq!(room_frames_for_hz(60, 1.0, true), 0.0);
    assert!(keep_frames_for_hz(30, 1.0, true) > 0.0);
    assert!(room_frames_for_hz(60, 0.0, false) > 0.0);

    // With 150 ms RTT, 14 ms step time, and frame_scale=1.0 (4 ms frame):
    // 60 Hz mode climbs the ladder [30 -> 40 -> 45 -> 50 -> 60] with k=10 and zero frame reserve.
    let mut c60 = Cadence60Controller::new(30, 20, 60, true).with_frame_scale(1.0);
    let mut last = c60.observe(14_000, 150, 4_000);
    for _ in 0..(WARMUP_EPOCHS_60HZ + UP_CONFIRM_60HZ * 6) {
        last = c60.observe(14_000, 150, 4_000);
    }
    assert_eq!(last.target_hz, 60);
    assert_eq!(last.kmax, 12);
    assert_eq!(last.input_delay_k, 10);
    assert_eq!(last.frame_reserve, 0.0);

    // Deadband [0.88, 0.95] at 60 Hz (14_666..15_832 us) holds steady without oscillation.
    for _ in 0..8 {
        let d = c60.observe(15_200, 150, 4_000);
        assert_eq!(d.target_hz, 60);
    }

    // Sustained overload confirmation (DOWN_CONFIRM_60HZ = 4 spike-filtered epochs):
    // 21_500 us (> 95% of 45 Hz budget = 21_110 us) holds for 2 median-shift epochs + 3 streak epochs, then drops to 40 Hz.
    assert_eq!(DOWN_CONFIRM_60HZ, 4);
    let mut dropped = c60.observe(21_500, 150, 4_000);
    for _ in 0..5 {
        if dropped.target_hz < 60 {
            break;
        }
        dropped = c60.observe(21_500, 150, 4_000);
    }
    assert_eq!(dropped.target_hz, 40);

    // Default mode (rate_60hz=false) at 150 ms RTT is capped at 50 Hz (8 / 0.160).
    let mut legacy = Cadence60Controller::new(30, 20, 60, false);
    let mut leg = legacy.observe(14_000, 150, 0);
    for _ in 0..(UP_CONFIRM_60HZ * 6) {
        leg = legacy.observe(14_000, 150, 0);
    }
    assert_eq!(leg.target_hz, 50);
    assert_eq!(leg.kmax, 8);
}

/// Freeze resistance: noisy warmup, 1-2 epoch 200 ms freeze spikes, 4-epoch 28 ms overload -> 30 Hz, and 2-epoch 12 ms fast rebound.
#[test]
fn cadence60_freeze_spike_warmup_and_fast_rebound() {
    assert_eq!(rolling_median_u64(&[12_000, 12_000, 12_000, 200_000, 200_000]), 12_000);
    assert_eq!(WARMUP_EPOCHS_60HZ, 3);
    assert_eq!(DOWN_CONFIRM_60HZ, 4);
    assert_eq!(REBOUND_CONFIRM_60HZ, 2);

    // 1. Noisy startup ticks during post-load warmup grace window never drop from 60 Hz.
    let mut ctrl = Cadence60Controller::new(60, 20, 60, true);
    assert_eq!(ctrl.warmup_remaining(), 3);
    for &noisy in &[90_000u64, 150_000, 45_000] {
        let d = ctrl.observe(noisy, 150, 4_000);
        assert_eq!(d.target_hz, 60);
    }
    assert_eq!(ctrl.warmup_remaining(), 0);

    // Establish steady 12 ms baseline at 60 Hz.
    for _ in 0..5 {
        let d = ctrl.observe(12_000, 150, 4_000);
        assert_eq!(d.target_hz, 60);
        assert!(!d.transient_freeze);
    }

    // 2. A 200 ms OS/shader freeze spike for 1-2 consecutive epochs does NOT drop tick_hz.
    let s1 = ctrl.observe(200_000, 150, 4_000);
    assert_eq!(s1.target_hz, 60);
    assert!(s1.transient_freeze);
    assert_eq!(s1.steady_busy_us, 12_000);
    let s2 = ctrl.observe(200_000, 150, 4_000);
    assert_eq!(s2.target_hz, 60);
    assert!(s2.transient_freeze);
    assert_eq!(s2.steady_busy_us, 12_000);
    // Recover back to 12 ms cleanly without any rate drop.
    for _ in 0..3 {
        assert_eq!(ctrl.observe(12_000, 150, 4_000).target_hz, 60);
    }

    // 3. Genuine sustained 28 ms overload (with clean post-warmup state) drops cleanly to 30 Hz on epoch 4.
    let mut load = Cadence60Controller::new(60, 20, 60, true).with_warmup_epochs(0);
    for _ in 0..(DOWN_CONFIRM_60HZ - 1) {
        assert_eq!(load.observe(28_000, 150, 4_000).target_hz, 60);
    }
    let dipped = load.observe(28_000, 150, 4_000);
    assert_eq!(dipped.target_hz, 30);
    assert_eq!(load.rebound_hz(), 60);

    // 4. Returning to 12 ms (< 0.80 * 16.667 ms = 13.33 ms) rebounds immediately to 60 Hz within 2 epochs!
    assert_eq!(load.observe(12_000, 150, 4_000).target_hz, 30);
    let rebounded = load.observe(12_000, 150, 4_000);
    assert_eq!(rebounded.target_hz, 60);
    assert_eq!(load.rebound_hz(), 0);
}

/// Pure-`core` absolute value helper for `f64` assertions without `std`.
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

/// `dt_for_hz` and accumulated step-time verification confirm 60 steps @ 60 Hz == 30 steps @ 30 Hz == 1.000 s.
#[test]
fn dt_for_hz_and_accumulated_step_time_invariance() {
    assert_eq!(dt_for_hz(0), 0.0);
    assert!(abs_f64(dt_for_hz(60) - (1.0 / 60.0)) <= 1.0e-15);
    assert!(abs_f64(dt_for_hz(30) - (1.0 / 30.0)) <= 1.0e-15);
    assert!(step_time_drift(60, 60, 1.0) <= 1.0e-12);
    assert!(step_time_drift(30, 30, 1.0) <= 1.0e-12);
    assert!(verify_step_time_invariance(60, 30, 1, 1.0e-12));
    assert!(verify_step_time_invariance(60, 30, 120, 1.0e-9));
    for &hz in &LADDER_60HZ {
        let t = accumulated_step_time(u64::from(hz), hz);
        assert!(abs_f64(t - 1.0) <= 1.0e-12);
        assert!(verify_step_time_invariance(60, hz, 1, 1.0e-12));
    }
}
