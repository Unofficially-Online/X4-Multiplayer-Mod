//! The power throttling record SetProcessInformation takes, the two Windows calls' types and the flag masks.
use x4::c::{c_int, c_uint};
use crate::win_ffi::c_ulong;

/// C's full_speed_state (PROCESS_POWER_THROTTLING_STATE): the record SetProcessInformation reads.
#[repr(C)]
pub struct FullSpeedState {
    /// The record's version (1).
    pub version: c_ulong,
    /// The throttling kinds this process controls.
    pub control_mask: c_ulong,
    /// The controlled kinds that are on (0: never throttled).
    pub state_mask: c_ulong,
}

/// winmm's timeBeginPeriod / timeEndPeriod: 0 (TIMERR_NOERROR) when the period was set or released.
pub type TimerPeriodFn = extern "C" fn(c_uint) -> c_uint;

/// The record's version.
pub const STATE_VERSION: c_ulong = 1;

/// ProcessPowerThrottling, SetProcessInformation's class.
pub const POWER_THROTTLING_CLASS: c_int = 4;

/// The masks tried in order: execution speed and timer resolution (Windows 11), then execution speed only.
pub const MASKS: [c_uint; 2] = [0x1 | 0x4, 0x1];

/// The shortest and longest timer period accepted, in milliseconds.
pub const PERIOD_MS_MIN: c_uint = 1;

/// The longest timer period accepted, in milliseconds.
pub const PERIOD_MS_MAX: c_uint = 15;
