//! SETA's numbers: X4's ramp, the session's rules, the causes of a cancel.
use core::ffi::{CStr, c_int};

/// The gate's stop reason for a lost site, reduced speed mode or a failure (docs/LOCKSTEP-REGISTRY.txt).
pub const STOP_REASON: u32 = 243;
/// X4 9.00's own SETA speed (the ramp's target X4 writes at 0x72d45b).
pub const FACTOR: f64 = 6.0;
/// X4's ramp up, in seconds (0x72d43b).
pub const RAMP_UP_SECONDS: f64 = 2.5;
/// X4's ramp down, in seconds (0x72d7fd).
pub const RAMP_DOWN_SECONDS: f64 = 0.5;
/// The X4 call sites that go to our stubs (frame, enter, leave, game over, STOP key, MD's availability).
pub const SITES: u32 = 6;
/// Ticks per second when the gate has no tick rate yet.
pub const DEFAULT_TICK_HZ: u32 = 30;

/// X4's conditions' reason "no SETA" (the player's own state, the same on every PC).
pub const REASON_NO_SETA: i32 = 1;
/// X4's conditions' reason "not at the controls" (the player's own state, the same on every PC).
pub const REASON_NO_CONTROLS: i32 = 4;
/// The largest reason a stock record carries (X4's conditions answer 1 to 13).
pub const REASON_MAX: i32 = 31;
/// Sector loading on, beside X4's reasons in the player's record: its vote is on.
pub const TELL_ON: i32 = 30;
/// Its vote is off.
pub const TELL_OFF: i32 = 31;
/// Sector loading on: ticks after which an unanswered interruption is told again.
pub const ASK_AGAIN_TICKS: u64 = 90;

x4::c_enum! {
    /// The session's rule (native_gate_seta, the host's choice, the same on every client): who has to ask.
    pub Rule: c_int {
        /// Every present player that votes.
        ALL = 1,
        /// More than half of them.
        MAJORITY = 2,
        /// The lowest present slot that plays.
        HOST = 3,
        /// Every start refused.
        OFF = 4,
    }
}

x4::c_enum! {
    /// Why the last cancel ended every vote (the HUD's line).
    pub Cause: c_int {
        /// No cancel yet.
        NONE = 0,
        /// X4 interrupted a voter while SETA ran.
        INTERRUPT = 1,
        /// A voter turned it off.
        WITHDREW = 2,
        /// A player joined.
        JOINED = 3,
        /// A player left.
        LEFT = 4,
        /// A client stood still a second (the relay's stall mark).
        STALL = 5,
        /// The first step of a session whose save holds votes.
        START = 6,
    }
}

/// The rule's name in the status row, index = the rule (0 for any other number).
pub const RULE_NAMES: [&CStr; 5] = [c"-", c"all", c"majority", c"host", c"off"];
