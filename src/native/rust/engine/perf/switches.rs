//! The perf switches: environment keys read at arming (X4MP_BACKGROUND, X4MP_BACKGROUND_WORKERS, X4MP_PICTURE).
//! A module keeps its own default for an unset key; '=0' turns a default-on switch off.
use core::ffi::CStr;

use x4::net;

/// Our bank writer (perf/bank_writer): 1 (unset: the default) the view-cache pass's objects written on X4's job
/// threads, 2 the same walk on the frame thread alone; '=0' (the off switch): X4's pass.
pub(crate) const BANK_PAR: &CStr = c"X4MP_BANK_PAR";

/// The value of the environment key `name` into `out`; its length, 0 when unset (or longer than `out`).
pub(crate) fn setting(name: &CStr, out: &mut [u8]) -> u32 {
    net::environment_variable(name, out)
}
