//! The self-time clock: TSC ticks spent in scope code, and their conversion to microseconds (C's keys.h).
use x4::float::to_u64_c;
use x4::os;

use super::state::STATE;

/// The CPU's time stamp counter.
pub fn tsc() -> u64 {
    os::timestamp_counter()
}

/// Start the clock: the performance counter, then the TSC.
pub fn clock_start() {
    STATE.qpc_start.set(os::performance_counter());
    STATE.tsc_start.set(tsc());
}

/// TSC ticks to microseconds, calibrated against the performance counter since the clock start; 0 before it.
pub fn microseconds(ticks: u64) -> u64 {
    let now = os::performance_counter();
    let frequency = os::performance_frequency();
    let tsc_now = tsc();
    let tsc_start = STATE.tsc_start.get();
    let qpc_start = STATE.qpc_start.get();
    if tsc_start == 0 || tsc_now <= tsc_start || now <= qpc_start || frequency <= 0 {
        return 0;
    }
    let us =
        ticks as f64 * ((now - qpc_start) as f64 * 1e6 / frequency as f64) / (tsc_now - tsc_start) as f64;
    if us >= 1.8e19 { u64::MAX } else { to_u64_c(us) }
}

/// Count the ticks since `since` as spent in scope code, this tick and ever.
pub fn count_spent(since: u64) {
    let spent = tsc().wrapping_sub(since);
    STATE.now.self_ticks.set(STATE.now.self_ticks.get().wrapping_add(spent));
    STATE.self_ticks.set(STATE.self_ticks.get().wrapping_add(spent));
}
