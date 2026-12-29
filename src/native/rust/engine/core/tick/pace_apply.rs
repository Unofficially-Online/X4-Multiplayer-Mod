//! The pace hold on the gate's thread, after the permit, before FrameTick (C's gate_pace_wait).
use x4::os;

use super::deadlines_compute::{deadline, pay, slip};
use super::pauses_apply::nap;
use super::state::{PACE, PACE_INPUTS_AT, PACE_SUM_US, PACE_US, TICK_HZ, TICK_PACE, frequency};

/// Holds a step that came early until its deadline; late inputs move the origin first, and what the clock owes is
/// paid.
pub fn wait() {
    PACE_US.set(0);
    if TICK_PACE.get() == 0 {
        return;
    }
    let frequency = frequency();
    let mut now = os::performance_counter();
    let start = now;
    let inputs_at = PACE_INPUTS_AT.get();
    PACE_INPUTS_AT.set(0);
    let mut pace = PACE.get();
    slip(&mut pace, inputs_at, frequency, TICK_HZ.get());
    pay(&mut pace, inputs_at, now, frequency, TICK_HZ.get());
    let until = deadline(&mut pace, now, frequency, TICK_HZ.get());
    PACE.set(pace);
    if until == 0 {
        return;
    }
    while now < until {
        nap(until.wrapping_sub(now).wrapping_mul(1_000_000) / frequency);
        now = os::performance_counter();
    }
    PACE_US.set((now.wrapping_sub(start).wrapping_mul(1_000_000) / frequency) as u64);
    PACE_SUM_US.set(PACE_SUM_US.get().wrapping_add(PACE_US.get()));
}

/// A disabled window discards the previous slip and keeps the counters.
pub fn note(tick: u64) {
    let mut pace = PACE.get();
    let enabled = tick >= super::state::DEBT_FROM.get() && tick < super::state::DEBT_TO.get();
    pace.debt_on = i32::from(enabled);
    if !enabled {
        pace.debt = 0;
    }
    PACE.set(pace);
}
