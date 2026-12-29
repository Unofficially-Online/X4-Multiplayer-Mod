//! The Lua methods gate.player_colours, gate.player_colours_set and gate.player_colours_status (UI thread).
use x4::lua::Lua;

use super::c_api;
use super::hooks_install::arm;
use super::set_decode::{configure, set_text};
use super::state::STATE;
use super::types::MAX_OBJECTS;

/// The longest set text taken: 24 bytes per object.
const SET_TEXT_BYTES: usize = MAX_OBJECTS * 24;

/// gate.player_colours(1, chunk, colours): configures (once) and arms; 1 armed (lua_player_colours).
pub fn player_colours(lua: &mut Lua) -> i32 {
    let chunk = lua.text(2);
    let colours = lua.text(3);
    let ok = lua.number(1) == 1.0
        && c_api::accept_ui() != 0
        && (STATE.armed.is_set() || configure(chunk, colours))
        && arm();
    lua.push_flag(ok);
    1
}

/// gate.player_colours_set('id:code,...'): this client's set; 1 taken (lua_player_colours_set).
pub fn player_colours_set(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let ok = c_api::accept_ui() != 0
        && STATE.armed.is_set()
        && text.is_some_and(|text| text.len() < SET_TEXT_BYTES && set_text(text));
    lua.push_flag(ok);
    1
}

/// gate.ui_function_env(function): the environment table a function of X4's Lua reads its globals from (a menu's file
/// keeps its own, which no addon sees); nil when it is no function or Lua's own doors are not found.
pub fn ui_function_env(lua: &mut Lua) -> i32 {
    if c_api::accept_ui() == 0 || c_api::push_function_env(lua.state()) == 0 {
        lua.push_nil();
    }
    1
}

/// gate.player_colours_status(): the PLAYER_COLOURS row, as srow_done keeps it (lua_player_colours_status).
pub fn player_colours_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; c_api::STATUS_BYTES];
    let n = c_api::status_done(&mut out);
    lua.push_text(&out[..n]);
    1
}
