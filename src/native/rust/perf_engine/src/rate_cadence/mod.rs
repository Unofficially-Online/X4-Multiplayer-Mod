//! Phase 6a (`perf/rate_cadence`): 60 Hz dynamic lockstep pacing, RTT-decoupled input delay `k`,
//! and game-time-second mod cadences invariant to step rate.
//! Switch `X4MP_RATE_60HZ`: 0 off (default) | 1 enabled. Fields `rc60_*` in the status row.
pub mod pacing;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

/// Environment switch key (`0` off default, `1` enabled).
const SWITCH: &CStr = c"X4MP_RATE_60HZ";
/// Sentinel indicating `MODE` has not yet been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_RATE_60HZ` mode.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Number of pacing recomputation updates recorded.
static UPDATES: AtomicU64 = AtomicU64::new(0);
/// Most recent sustainable target tick rate (Hz).
static TARGET_HZ: AtomicU32 = AtomicU32::new(0);
/// Most recent RTT-decoupled input delay `k` (steps).
static INPUT_DELAY_K: AtomicU32 = AtomicU32::new(0);
/// Most recent effective `kmax` ceiling (8 at <= 40 Hz, up to 12 above 40 Hz in 60 Hz mode).
static EFFECTIVE_KMAX: AtomicU32 = AtomicU32::new(0);
/// Most recent observed p90 step time in microseconds.
static LAST_STEP_US_P90: AtomicU64 = AtomicU64::new(0);
/// Cumulative periodic mod cadence fires dispatched.
static CADENCE_FIRES: AtomicU64 = AtomicU64::new(0);

/// Decode a switch setting of length `k` and first byte `first` (`unset` when `k == 0`).
pub(crate) fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// Active `X4MP_RATE_60HZ` mode: 0 off (default), 1 enabled.
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::switches::setting(SWITCH, &mut text);
            let m = mode_of(k, text[0], 1, 0);
            MODE.store(m, Release);
            m
        }
        m => m,
    }
}

/// True when `X4MP_RATE_60HZ=1`.
pub fn enabled() -> bool {
    mode() == 1
}

/// Record a pacing calculation update for status telemetry.
pub fn record_pacing(step_us_p90: u64, target_hz: u32, input_delay_k: u32) {
    let kmax = pacing::kmax_for_hz(target_hz, pacing::KMAX_BASE, enabled());
    UPDATES.fetch_add(1, Relaxed);
    LAST_STEP_US_P90.store(step_us_p90, Relaxed);
    TARGET_HZ.store(target_hz, Relaxed);
    INPUT_DELAY_K.store(input_delay_k, Relaxed);
    EFFECTIVE_KMAX.store(kmax, Relaxed);
}

/// Record a full 60 Hz cadence decision for status telemetry.
pub fn record_pacing_60hz(step_us_p90: u64, decision: pacing::Cadence60Decision) {
    UPDATES.fetch_add(1, Relaxed);
    LAST_STEP_US_P90.store(step_us_p90, Relaxed);
    TARGET_HZ.store(decision.target_hz, Relaxed);
    INPUT_DELAY_K.store(decision.input_delay_k, Relaxed);
    EFFECTIVE_KMAX.store(decision.kmax, Relaxed);
}

/// Record periodic game-time cadence triggers fired on a step.
pub fn record_cadence_fires(count: u64) {
    if count != 0 {
        CADENCE_FIRES.fetch_add(count, Relaxed);
    }
}

/// Restore any runtime hook state at gate shutdown (always succeeds for pure pacing logic).
pub fn restore() -> bool {
    true
}

/// Emit `rc60_*` telemetry fields into the perf status row once the switch has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = MODE.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("rc60_mode", u64::from(m));
    row.u64("rc60_updates", UPDATES.load(Relaxed));
    row.u64("rc60_target_hz", u64::from(TARGET_HZ.load(Relaxed)));
    row.u64("rc60_k", u64::from(INPUT_DELAY_K.load(Relaxed)));
    row.u64("rc60_kmax", u64::from(EFFECTIVE_KMAX.load(Relaxed)));
    row.u64("rc60_step_p90_us", LAST_STEP_US_P90.load(Relaxed));
    row.u64("rc60_cadence_fires", CADENCE_FIRES.load(Relaxed));
}
