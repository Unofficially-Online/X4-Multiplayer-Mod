//! The Lua methods gate.save_arm, gate.save_file and gate.save_result (C's session/lua/periodic_save_lua.h).
use x4::Row;
use x4::float::{floor, to_i32_c, to_u64_c};
use x4::lua::Lua;

use super::types::{FILE_TEXT_BYTES, RESULT_TEXT_BYTES, TICK_MOST_LUA};
use super::{c_api, result_write, save_arm};

/// gate.save_arm(T, save_folder[, drop[, raw[, level]]]): 1 when armed; an armed tick also keeps area jobs out
/// of the save's step (C's lua_save_arm).
pub fn save_arm(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let drop = lua.number(3);
    let raw = lua.number(4);
    let level = lua.number(5);
    let folder = lua.text_c(2);
    let mut ok = 0;
    if tick.is_finite()
        && floor(tick) == tick
        && tick > 0.0
        && tick <= TICK_MOST_LUA
        && (!drop.is_finite() || (floor(drop) == drop && drop >= 0.0 && drop < tick))
    {
        // No area job in flight over the save (determinism/threads/area_jobs.h): every PC that asks for it answers them
        // behind the same step, also one whose own arming is refused.
        c_api::area_save_at(to_u64_c(tick), c_api::issued());
        ok = save_arm::arm(
            to_u64_c(tick),
            folder,
            if drop.is_finite() { to_u64_c(drop) } else { 0 },
            if raw.is_finite() && (raw == 1.0 || raw == 2.0) { to_i32_c(raw) } else { 0 },
            if level.is_finite() && floor(level) == level && (1.0..=9.0).contains(&level) {
                to_i32_c(level)
            } else {
                0
            },
        );
    }
    lua.push_number(f64::from(ok));
    1
}

/// The tick argument of gate.save_file / gate.save_result: a whole number in 1..2^32-1, else 0 (C's
/// lua_save_tick).
fn tick_of(lua: &Lua) -> u64 {
    let t = lua.number(1);
    if t.is_finite() && floor(t) == t && t > 0.0 && t <= TICK_MOST_LUA { to_u64_c(t) } else { 0 }
}

/// gate.save_file([T]): save T's file relative to the save folder once its hash is done; nil before (C's
/// lua_save_file).
pub fn save_file(lua: &mut Lua) -> i32 {
    let mut out = [0u8; FILE_TEXT_BYTES];
    let n =
        if c_api::accept_ui() != 0 { result_write::file(tick_of(lua), &mut Row::begin(&mut out)) } else { 0 };
    push_text_or_nil(lua, &out, n);
    1
}

/// gate.save_result([T]): save T's result row; nil when there is none (C's lua_save_result).
pub fn save_result(lua: &mut Lua) -> i32 {
    let mut out = [0u8; RESULT_TEXT_BYTES];
    let n = if c_api::accept_ui() != 0 {
        result_write::result(tick_of(lua), &mut Row::begin(&mut out))
    } else {
        0
    };
    push_text_or_nil(lua, &out, n);
    1
}

/// The text's first `n` bytes, or nil for 0 (lua_pushlstring / lua_pushnil).
fn push_text_or_nil(lua: &mut Lua, out: &[u8], n: usize) {
    if n != 0 {
        lua.push_text(&out[..n]);
    } else {
        lua.push_nil();
    }
}
