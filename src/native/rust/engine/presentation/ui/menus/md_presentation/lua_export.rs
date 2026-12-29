//! Lua: gate.md_presentation(1), gate.md_presentation_help(on), gate.md_presentation_status(),
//! gate.md_menu_state(1), gate.md_menu_state_status() (the probe, frame thread).
use x4::Row;
use x4::lua::Lua;

use super::c_api;
use super::help_set::help;
use super::hook_install::{arm, menu_state_arm};
use super::raise_marks;
use super::status_write::{menu_state_status, status};

/// A row of `out`'s size pushed as text, empty when the row is (C: pushlstring of n > 0 ? n : 0).
fn push_row(lua: &mut Lua, out: &mut [u8], write: fn(&mut Row)) {
    let length = {
        let mut row = Row::begin(out);
        write(&mut row);
        row.end()
    };
    lua.push_text(&out[..length.max(0) as usize]);
}

/// gate.md_presentation(1): 1 armed (C: lua_md_presentation).
pub fn md_presentation(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && arm();
    lua.push_flag(armed);
    1
}

/// gate.md_presentation_help(on): 1 when set (C: lua_md_presentation_help).
pub fn md_presentation_help(lua: &mut Lua) -> i32 {
    let set = c_api::accept_ui() && help(i32::from(lua.number(1) == 1.0));
    lua.push_flag(set);
    1
}

/// gate.md_presentation_status(): the OWNER_PRESENTATION row (C: lua_md_presentation_status).
pub fn md_presentation_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 512];
    push_row(lua, &mut out, status);
    1
}

/// gate.md_raise_marks(on): our marks around a script's Lua event; 1 while they are on.
pub fn md_raise_marks(lua: &mut Lua) -> i32 {
    let on = c_api::accept_ui() && raise_marks::set(lua.number(1) == 1.0);
    lua.push_flag(on);
    1
}

/// gate.md_menu_state(1): 1 armed (C: lua_md_menu_state).
pub fn md_menu_state(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && menu_state_arm();
    lua.push_flag(armed);
    1
}

/// gate.md_menu_state_status(): the MD_MENU_STATE_ARMED row (C: lua_md_menu_state_status).
pub fn md_menu_state_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 96];
    push_row(lua, &mut out, menu_state_status);
    1
}
