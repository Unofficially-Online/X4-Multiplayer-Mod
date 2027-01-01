//! The simulation thread's frame, from its pathing kick to its next wait for FrameTick (C's gate_sim_begin /
//! gate_sim_end): is the simulation the limit?
use x4::os;

use super::state::{SIM_STARTED, SIM_US, frequency};

/// The microseconds in `ticks` counter ticks at `frequency` (0 without a frequency), as C's integer math.
fn ticks_to_us(ticks: i64, frequency: i64) -> u64 {
    if frequency == 0 {
        return 0;
    }
    (ticks.wrapping_mul(1_000_000) / frequency) as u64
}

/// The pathing kick: the frame starts.
pub fn begin() {
    SIM_STARTED.set(os::performance_counter());
    crate::perf::step_gap::entered();
    crate::perf::step_parts::worker_begins();
}

/// The FrameTick wait: the frame's length noted, the start cleared; nothing without a start.
pub fn end() {
    if SIM_STARTED.get() == 0 {
        return;
    }
    let now = os::performance_counter();
    let frequency = frequency();
    SIM_US.set(ticks_to_us(now.wrapping_sub(SIM_STARTED.get()), frequency));
    SIM_STARTED.set(0);
    crate::perf::step_gap::ended();
    crate::perf::step_parts::worker_waits();
}
