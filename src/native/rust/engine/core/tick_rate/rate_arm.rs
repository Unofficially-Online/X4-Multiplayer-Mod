//! Arming (the UI thread, before the start): the rate limits, the test load and the reset at the gate's start.
use x4::{CText, float, net};

use super::c_api::{tick_base, tick_hz, tick_hz_valid};
use super::state::STATE;
use super::types::{Entry, TEST_MS_MAX};

/// True when `X4MP_RATE_120HZ=1` is set in the process environment.
fn rate_120hz_env() -> bool {
    let mut buf = [0u8; 4];
    net::environment_variable(c"X4MP_RATE_120HZ", &mut buf) == 1 && buf[0] == b'1'
}

/// gate.tick_dynamic(lo, hi): both valid whole rates, lo <= hi, the configured rate within them (C's trate_configure).
/// After the start only the values already armed pass (a reloaded UI state).
pub fn configure(lo: f64, hi: f64, started: bool) -> bool {
    if !((1.0..=1000.0).contains(&lo)
        && (1.0..=1000.0).contains(&hi)
        && lo == f64::from(float::to_u32_c(lo))
        && hi == f64::from(float::to_u32_c(hi)))
    {
        return false;
    }
    let a = float::to_u32_c(lo);
    let mut b = float::to_u32_c(hi);
    if b == 60 && rate_120hz_env() {
        b = 120;
    }
    if !tick_hz_valid(a) || !tick_hz_valid(b) || a > b || tick_base() < a || tick_base() > b {
        return false;
    }
    if started {
        return STATE.armed.get() != 0 && STATE.min_hz.get() == a && STATE.max_hz.get() == b;
    }
    STATE.armed.set(1);
    STATE.min_hz.set(a);
    STATE.max_hz.set(b);
    STATE.hz_hi.set(tick_hz());
    STATE.hz_lo.set(STATE.hz_hi.get());
    true
}

/// Clears everything at the gate's start, the arming too (C's trate_reset).
pub fn reset() {
    STATE.armed.set(0);
    STATE.max_hz.set(0);
    STATE.min_hz.set(0);
    STATE.ring.fill(Entry::EMPTY);
    STATE.epoch.set(0);
    STATE.fresh.set(0);
    STATE.pending.set(0);
    STATE.copies.set(0);
    STATE.entries_seen.set(0);
    STATE.last_tick.set(0);
    STATE.switches.set(0);
    STATE.hz_hi.set(0);
    STATE.hz_lo.set(0);
    STATE.last_to.set(0);
    STATE.last_from.set(0);
    STATE.why.set(CText::of(c"none"));
    STATE.load_since.set(0);
    STATE.load_last.set(0);
    STATE.load_stalls.set(0);
    STATE.load_reports.set(0);
    STATE.load_max_us.set(0);
    STATE.load_n.set(0);
    STATE.load_sum_us.set(0);
    STATE.units.set(0);
    STATE.test_ms.set(0);
    STATE.test_steps.set(0);
    STATE.test_to.set(0);
    STATE.test_from.set(0);
}

/// gate.tick_test_load(ms, from, to): a hold of ms per step on steps from..to-1 (C's trate_test_configure).
/// After the start only the values already set pass (a reloaded UI state).
pub fn test_configure(ms: f64, from: f64, to: f64, started: bool) -> bool {
    if !(ms >= 0.0
        && ms <= f64::from(TEST_MS_MAX)
        && from >= 1.0
        && to >= from
        && ms == f64::from(float::to_u32_c(ms)))
    {
        return false;
    }
    if started {
        return STATE.test_ms.get() == float::to_u32_c(ms)
            && STATE.test_from.get() == float::to_u64_c(from)
            && STATE.test_to.get() == float::to_u64_c(to);
    }
    STATE.test_ms.set(float::to_u32_c(ms));
    STATE.test_from.set(float::to_u64_c(from));
    STATE.test_to.set(float::to_u64_c(to));
    true
}

/// Step `tick` holds the test load (C's trate_test_due).
pub fn test_due(tick: u64) -> bool {
    STATE.test_ms.get() != 0 && tick >= STATE.test_from.get() && tick < STATE.test_to.get()
}
