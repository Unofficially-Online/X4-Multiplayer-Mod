//! The pace record (C's gate_pace_state: the gate's own and the tests' and render's copies) and the rate and
//! pacing constants.
use core::ffi::c_uint;

/// C's gate_pace_state: the pacing origin and the steps since, in the performance counter's unit.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PaceState {
    /// The counter at the origin (0: not started).
    pub origin: i64,
    /// Steps paced since the origin.
    pub count: u64,
    /// Times a frame past the catch-up limit set the origin again.
    pub rebases: u64,
    /// Times late inputs moved the origin.
    pub slips: u64,
    /// The sum of those moves.
    pub slipped: i64,
    /// Whether this step may accrue debt.
    pub debt_on: i32,
    /// Time left to recover from the last slip, in counter units.
    pub debt: i64,
    /// Time already recovered.
    pub debt_paid: i64,
    /// Steps held until a deadline.
    pub holds: u64,
    /// Slips that opened a debt.
    pub debt_made: u64,
    /// Steps that spent some of their hold on debt.
    pub debt_steps: u64,
    /// Further slips that cancelled a pending recovery.
    pub debt_dropped: u64,
}

/// The gate's own rate before gate.tick_rate.
pub const TICK_HZ_DEFAULT: c_uint = 60;

/// The slowest whole rate accepted.
pub const TICK_HZ_MIN: c_uint = 20;

/// The fastest whole rate accepted (`20..=120 Hz`; default sessions stay at `30`/`60 Hz` unless opted in).
pub const TICK_HZ_MAX: c_uint = 120;

/// A frame later than this past its deadline sets the origin again, in milliseconds.
pub const PACE_CATCHUP_MS: i64 = 250;

/// The last stretch of a pace hold spent spinning, in microseconds.
pub const PACE_SPIN_US: i64 = 1000;

/// Late inputs move the origin by their lateness plus this cushion, in microseconds.
pub const PACE_SLIP_CUSHION_US: i64 = 2000;

/// Below this wait a pause only yields, in microseconds.
pub const WAIT_YIELD_US: i64 = 200;

/// One nap of a pause, in microseconds.
pub const WAIT_NAP_US: i64 = 100;

/// Above this wait a pause sleeps a millisecond, in microseconds.
pub const WAIT_SPIN_US: i64 = 20000;
