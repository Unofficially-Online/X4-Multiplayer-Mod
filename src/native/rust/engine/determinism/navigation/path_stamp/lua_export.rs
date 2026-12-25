//! The gate.* method of path stamp (C: determinism/navigation/lua/path_stamp_lua.h); it is armed by
//! gate.path_parallel's fourth argument (path_parallel_lua.h, C).
use x4::lua::Lua;

use super::c_api;
use super::status_write::status;

/// Bytes of the status row's buffer.
const STATUS_BYTES: usize = 4096;

/// gate.path_stamp_status(): the PATH_STAMP row, or nil.
pub fn path_stamp_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_row(c"path_stamp_status", &mut out, |row| {
        if c_api::accept_ui() != 0 {
            status(row);
            row.end()
        } else {
            0
        }
    });
    1
}
