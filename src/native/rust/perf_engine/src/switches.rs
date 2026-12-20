//! Environment switch helper for the 60 Hz `perf_engine` crate.
use core::ffi::CStr;

use x4::net;

/// Read environment key `name` into `out`; returns its byte length, or 0 when unset or too long.
pub fn setting(name: &CStr, out: &mut [u8]) -> u32 {
    net::environment_variable(name, out)
}
