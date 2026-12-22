//! The gate owns the build counters and the session. It also supplies the hash and timing row.
use x4::CText;
use x4::c::*;
use crate::win_ffi::c_long;

use super::lua_export;

/// Hash all argument bytes, including embedded zeroes. The gate writes a trailing NUL.
pub fn digest(data: &[u8], out: &mut [u8; 65]) -> bool {
    digest_c(data.as_ptr(), data.len(), out.as_mut_ptr().cast()) != 0
}

/// The number of bytes in the frame row, or zero on failure.
pub fn frame_timing(out: &mut [u8]) -> usize {
    timing_c(out.as_mut_ptr().cast(), out.len()) as usize
}

x4::c_api! {
    module "core/gate_lua_misc" prefix x4gateluamisc;
    lua {
        lua_tick_rate = lua_export::tick_rate;
        lua_qpc_us = lua_export::qpc_us;
        lua_x4_build = lua_export::build;
        lua_sha256 = lua_export::sha256;
        lua_frame_timing = lua_export::frame_timing;
    }
    imports {
        fn used() -> c_int = "used";
        fn configure(hz: f64, pace: f64, started: c_int) -> c_int = "gate_tick_configure(hz, pace, started)";
        fn build_number() -> u32 = "x4_builds[x4_build].number";
        fn build_name() -> CText = "x4_builds[x4_build].name";
        fn unmapped() -> c_long = "x4_unmapped";
        fn first() -> u32 = "x4_unmapped_first";
        fn reverse() -> c_long = "x4_unmapped_back";
        fn reverse_first() -> u32 = "x4_unmapped_back_first";
        fn foreign_status(out: *mut c_char, capacity: usize) -> c_int = "foreign_status(out, capacity)";
        fn digest_c(data: *const u8, length: usize, out: *mut c_char) -> c_int =
            "digest_hex(data, length, out)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn timing_c(out: *mut c_char, capacity: usize) -> c_int = "frame_timing_status(out, capacity)";
    }
}
