//! Lua: gate.md_fullscreen(1), gate.md_fullscreen_owner(), gate.md_fullscreen_status() (the probe, frame thread).
use x4::Row;
use x4::lua::Lua;

use super::c_api;
use super::scenes_find::{live_owner, stream_owner};
use super::session_arm::arm;
use super::status_write::status;

/// gate.md_fullscreen(1): 1 armed (C: lua_md_fullscreen).
pub fn md_fullscreen(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && arm();
    lua.push_flag(armed);
    1
}

/// gate.md_fullscreen_owner(): the slot whose full-screen cutscene is live now, 0 none or everybody's; with (1)
/// the slot whose live stream runs, 0 none (C: lua_md_fullscreen_owner).
pub fn md_fullscreen_owner(lua: &mut Lua) -> i32 {
    let stream = lua.number(1) == 1.0;
    let owner = match (c_api::accept_ui(), stream) {
        (false, _) => 0,
        (true, true) => stream_owner(),
        (true, false) => live_owner(),
    };
    lua.push_number(f64::from(owner));
    1
}

/// gate.md_fullscreen_status(): the MD_FULLSCREEN row; an empty text when srow_done answers 0 or less, as C
/// pushes `n > 0 ? n : 0` bytes (C: lua_md_fullscreen_status).
pub fn md_fullscreen_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1600];
    out[0] = 0;
    let answer = {
        let mut row = Row::begin(&mut out);
        status(&mut row);
        row.end()
    };
    let n = c_api::status_done(&mut out, answer);
    lua.push_text(&out[..usize::try_from(n).unwrap_or(0)]);
    1
}
