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
    /// What the clock is behind real time and will make up, in counter units.
    pub debt: i64,
    /// Time already recovered.
    pub debt_paid: i64,
    /// Steps held until a deadline.
    pub holds: u64,
    /// Times the clock lost time it shall make up.
    pub debt_made: u64,
    /// Steps that paid some of it back.
    pub debt_steps: u64,
    /// Times more was lost than it makes up.
    pub debt_dropped: u64,
    /// How long before its time, less the cushion, a step held its inputs: the least of the present steps.
    pub lead_low: i64,
    /// The same of the steps before them.
    pub lead_before: i64,
    /// Steps counted for the two.
    pub lead_steps: u64,
}

/// The gate's own rate before gate.tick_rate.
pub const TICK_HZ_DEFAULT: c_uint = 60;

/// The slowest whole rate accepted.
pub const TICK_HZ_MIN: c_uint = 20;

/// The fastest whole rate accepted (`20..=120 Hz`).
pub const TICK_HZ_MAX: c_uint = 120;

/// A frame later than this past its deadline sets the origin again, in milliseconds.
pub const PACE_CATCHUP_MS: i64 = 250;

/// The last stretch of a pace hold spent spinning, in microseconds.
pub const PACE_SPIN_US: i64 = 1000;

/// Maximum late-input slip cushion, in microseconds (scaled as `min(2000, step_us / 6)` at high Hz).
pub const PACE_SLIP_CUSHION_US: i64 = 2000;

/// What the clock may be behind real time and still make up, in milliseconds.
pub const PACE_OWED_MS: i64 = 2000;

/// The part of a step paid back at most: one twentieth, 5 %.
pub const PACE_PAY_PART: i64 = 20;

/// A step pays no more than the inputs of this many steps, and of as many before them, left over.
pub const PACE_LEAD_STEPS: u64 = 8;

/// Below this wait a pause only yields, in microseconds.
pub const WAIT_YIELD_US: i64 = 200;

/// One nap of a pause, in microseconds.
pub const WAIT_NAP_US: i64 = 100;

/// Above this wait a pause sleeps a millisecond, in microseconds.
pub const WAIT_SPIN_US: i64 = 20000;
