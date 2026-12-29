//! What the tick keeps: the rate, the pace and the simulation clock as C statics under their C names (hubs:
//! some thirty C modules read them in hot code), and the nap timers.
use core::ffi::{c_int, c_uint};

use x4::thread::Handle;
use x4::{Address, AtomicI64, Cell, Ordering, ThreadLocal, os};

use super::types::{PaceState, TICK_HZ_DEFAULT};

/// Cached QueryPerformanceFrequency result (constant per Windows boot; 0 until first queried).
static QPF_CACHED: AtomicI64 = AtomicI64::new(0);

/// Performance counter frequency in counts per second, cached after the first query.
#[inline]
pub fn frequency() -> i64 {
    let cached = QPF_CACHED.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let freq = os::performance_frequency();
    if freq != 0 {
        QPF_CACHED.store(freq, Ordering::Relaxed);
    }
    freq
}

x4::hub! {
    /// The rate of the step that runs now (tick_rate may change it at a step); set by gate.tick_rate.
    pub static TICK_HZ: Cell<c_uint> = Cell::new(TICK_HZ_DEFAULT) => "gate_tick_hz";
}
x4::hub! {
    /// The configured rate, the session's start rate (UI thread, before the start).
    pub static TICK_BASE: Cell<c_uint> = Cell::new(TICK_HZ_DEFAULT) => "gate_tick_base";
}
x4::hub! {
    /// 1 when steps are paced to real time (UI thread, before the start).
    pub static TICK_PACE: Cell<c_int> = Cell::new(0) => "gate_tick_pace";
}
x4::hub! {
    /// SETA's speed factor of the step that runs now, 1 without SETA (session/seta writes it at a step).
    pub static STEP_SPEED: Cell<f64> = Cell::new(1.0) => "gate_step_speed";
}
x4::hub! {
    /// The counter at the simulation thread's pathing kick (0: none open); the sampler reads it.
    pub static SIM_STARTED: Cell<i64> = Cell::new(0) => "gate_sim_started";
}
x4::hub! {
    /// The last simulation frame's length, kick to FrameTick wait, in microseconds.
    pub static SIM_US: Cell<u64> = Cell::new(0) => "gate_sim_us";
}
x4::hub! {
    /// The gate's pace (main thread; tick_rate rebases it, render peeks at it).
    pub static PACE: Cell<PaceState> =
        Cell::new(PaceState {
            origin: 0, count: 0, rebases: 0, slips: 0, slipped: 0, debt_on: 0, debt: 0, debt_paid: 0,
            holds: 0, debt_made: 0, debt_steps: 0, debt_dropped: 0,
            lead_low: 0, lead_before: 0, lead_steps: 0,
        }) => "gate_pace";
}
x4::hub! {
    /// The last pace hold, in microseconds.
    pub static PACE_US: Cell<u64> = Cell::new(0) => "gate_pace_us";
}
x4::hub! {
    /// The sum of the pace holds, in microseconds.
    pub static PACE_SUM_US: Cell<u64> = Cell::new(0) => "gate_pace_sum_us";
}
x4::hub! {
    /// When the next step's inputs were first held, 0 unknown (render_frames sets it; the pace wait takes
    /// it).
    pub static PACE_INPUTS_AT: Cell<i64> = Cell::new(0) => "gate_pace_inputs_at";
}

/// The pace nap's timer (C's function-local statics of gate_pace_nap; the main thread only).
#[repr(C, align(16))]
pub struct State {
    /// The high-resolution timer, None when Windows has none.
    pub nap_timer: Cell<Option<Handle>>,
    /// 1 once the timer was asked for.
    pub nap_tried: Cell<c_int>,
}

/// The one state.
pub static STATE: State = State { nap_timer: Cell::new(None), nap_tried: Cell::new(0) };

/// Each thread's pause timer (C's _Thread_local gate_wait_timer; NULL until made or when Windows has none).
pub static WAIT_TIMER: ThreadLocal<Address> = ThreadLocal::new(Address::NULL);

/// 1 once this thread asked for its pause timer (C's _Thread_local gate_wait_timer_tried).
pub static WAIT_TIMER_TRIED: ThreadLocal<c_int> = ThreadLocal::new(0);

x4::hub! {
    /// First step on which recovery is enabled.
    pub static DEBT_FROM: Cell<u64> = Cell::new(0) => "gate_pace_debt_from";
}
x4::hub! {
    /// First step after the recovery window.
    pub static DEBT_TO: Cell<u64> = Cell::new(0) => "gate_pace_debt_to";
}
