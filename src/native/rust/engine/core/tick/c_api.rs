//! What the C unit sees of the tick while C code still reads it (tools/dev/rust_shell.py): the rate, pace and
//! simulation clock under their C names for some thirty modules, the step lengths, the pace math the tests
//! and render call with their own records, the waits; the pause timers' words.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::Address;
use x4::c::void as c_void;
use x4::c::*;
use x4::thread::Handle;

use super::state::{
    DEBT_FROM, DEBT_TO, PACE, PACE_INPUTS_AT, PACE_SUM_US, PACE_US, SIM_STARTED, SIM_US, STEP_SPEED,
    TICK_BASE, TICK_HZ, TICK_PACE,
};
use super::types::{
    PACE_CATCHUP_MS, PACE_LEAD_STEPS, PACE_OWED_MS, PACE_PAY_PART, PACE_SLIP_CUSHION_US, PACE_SPIN_US,
    PaceState, TICK_HZ_DEFAULT, TICK_HZ_MAX, TICK_HZ_MIN, WAIT_NAP_US, WAIT_SPIN_US, WAIT_YIELD_US,
};
use super::{deadlines_compute, dt_compute, frames_count, pace_apply, pauses_apply, rate_set};

/// A caller's pace record (C dereferences it: NULL ends the process, as C's fault).
fn pace_of<'a>(p: *mut PaceState) -> &'a mut PaceState {
    slice_mut(p, 1).first_mut().expect("gate_pace: p")
}

/// A pause timer as a thread-local's word (NULL for none).
pub fn timer_word(timer: Option<Handle>) -> Address {
    timer.map_or(Address::NULL, |handle| Address::new(handle.raw() as usize))
}

/// The pause timer a thread-local's word holds.
pub fn timer_of(word: Address) -> Option<Handle> {
    Handle::from_raw(word.value() as *mut c_void)
}

x4::c_api! {
    module "core/tick" prefix x4tick;
    hubs {
        gate_tick_hz: c_uint = TICK_HZ;
        gate_tick_base: c_uint = TICK_BASE;
        gate_tick_pace: c_int = TICK_PACE;
        gate_step_speed: f64 = STEP_SPEED;
        gate_sim_started: LargeInteger = SIM_STARTED;
        gate_sim_us: u64 = SIM_US;
        gate_pace: PaceState = PACE;
        gate_pace_debt_from: u64 = DEBT_FROM;
        gate_pace_debt_to: u64 = DEBT_TO;
        gate_pace_us: u64 = PACE_US;
        gate_pace_sum_us: u64 = PACE_SUM_US;
        gate_pace_inputs_at: i64 = PACE_INPUTS_AT;
    }
    functions {
        fn gate_tick_hz_valid(hz: c_uint) -> c_int = flag(dt_compute::hz_valid(hz));
        fn gate_tick_dt() -> f64 = dt_compute::tick_dt();
        fn gate_step_dt() -> f64 = dt_compute::step_dt();
        fn gate_tick_configure(hz: f64, pace: f64, started: c_int) -> c_int =
            flag(rate_set::configure(hz, pace, started != 0));
        fn gate_sim_begin() = frames_count::begin();
        fn gate_sim_end() = frames_count::end();
        fn gate_pace_debt_note(tick: u64) = pace_apply::note(tick);
        fn gate_pace_slip(p: *mut PaceState, inputs_at: i64, freq: i64, hz: c_uint) -> c_int =
            flag(deadlines_compute::slip(pace_of(p), inputs_at, freq, hz));
        fn gate_pace_pay(p: *mut PaceState, inputs_at: i64, now: i64, freq: i64, hz: c_uint) -> i64 =
            deadlines_compute::pay(pace_of(p), inputs_at, now, freq, hz);
        fn gate_pace_deadline(p: *mut PaceState, now: i64, freq: i64, hz: c_uint) -> i64 =
            deadlines_compute::deadline(pace_of(p), now, freq, hz);
        fn gate_pace_peek(p: *const PaceState, now: i64, freq: i64, hz: c_uint) -> i64 =
            deadlines_compute::peek(refer(p).expect("gate_pace_peek: p"), now, freq, hz);
        fn gate_pace_nap(left_us: i64) = pauses_apply::nap(left_us);
        fn gate_wait_pause(since: *const LargeInteger) =
            pauses_apply::pause(refer(since).expect("gate_wait_pause: since").0);
        fn gate_pace_wait() = pace_apply::wait();
    }
    constants {
        GATE_TICK_HZ_DEFAULT = TICK_HZ_DEFAULT;
        GATE_TICK_HZ_MIN = TICK_HZ_MIN;
        GATE_TICK_HZ_MAX = TICK_HZ_MAX;
        GATE_PACE_CATCHUP_MS = PACE_CATCHUP_MS;
        GATE_PACE_SPIN_US = PACE_SPIN_US;
        GATE_PACE_SLIP_CUSHION_US = PACE_SLIP_CUSHION_US;
        GATE_PACE_OWED_MS = PACE_OWED_MS;
        GATE_PACE_PAY_PART = PACE_PAY_PART;
        GATE_PACE_LEAD_STEPS = PACE_LEAD_STEPS;
        GATE_WAIT_YIELD_US = WAIT_YIELD_US;
        GATE_WAIT_NAP_US = WAIT_NAP_US;
        GATE_WAIT_SPIN_US = WAIT_SPIN_US;
    }
    layouts {
        type gate_pace_state = PaceState {
            origin: origin, count: count, rebases: rebases, slips: slips, slipped: slipped,
            debt_on: debt_on, debt: debt, debt_paid: debt_paid, holds: holds, debt_made: debt_made,
            debt_steps: debt_steps, debt_dropped: debt_dropped,
            lead_low: lead_low, lead_before: lead_before, lead_steps: lead_steps
        };
    }
}
