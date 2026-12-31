//! gate.ui_lazy(mode[, from, to]), its callers, status and rows (from tools/dev/native_gate_probe.lua, the UI
//! thread). The probe arms UI lazy before the snapshot load and reads its rows.
use x4::lua::Lua;
use x4::state::CText;
use x4::{Row, float, math};

use super::c_api;
use super::state::STATE;
use super::status_write::{write_callers, write_status};
use super::types::{MODE_BLOCK, MODE_KEY, MODE_OBSERVE};
use super::updates_arm::arm;
use super::window_set::set_window;

/// gate.ui_lazy_status's buffer (C's `char out[2048]`).
const STATUS_BYTES: usize = 2048;
/// gate.ui_lazy_row's buffer (C's `char out[288]`).
const ROW_BYTES: usize = 288;
/// 2^53: the first double past which a whole number is no longer exact (C's 9007199254740992.0).
const EXACT_LIMIT: f64 = 9_007_199_254_740_992.0;

/// The first `n` bytes of `out`, or nil when there are none.
fn push_text_or_nil(lua: &mut Lua, out: &[u8], n: i32) -> i32 {
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// The mode a text names: 'block', 'key' or 'observe'; -1 for anything else (C compares length, then bytes).
fn mode_of(text: Option<&[u8]>) -> i32 {
    match text {
        Some(b"block") => MODE_BLOCK,
        Some(b"key") => MODE_KEY,
        Some(b"observe") => MODE_OBSERVE,
        _ => -1,
    }
}

/// A row index: a whole number from 0 below 2^53 (C's checks in order).
fn is_index(value: f64) -> bool {
    (0.0..EXACT_LIMIT).contains(&value) && math::floor(value) == value
}

/// gate.ui_lazy(mode, from, to): 1 when armed in that mode (from..to: the ticks whose every call is a row).
pub fn ui_lazy(lua: &mut Lua) -> i32 {
    let m = mode_of(lua.text(1));
    let from = lua.number(2);
    let to = lua.number(3);
    let mut window = true;
    if math::isfinite(from) && math::isfinite(to) && to > 0.0 {
        window = from >= 1.0
            && to >= from
            && to < EXACT_LIMIT
            && math::floor(from) == from
            && math::floor(to) == to
            && set_window(float::to_u64_c(from), float::to_u64_c(to));
    }
    lua.push_flag(m > 0 && window && arm(m));
    1
}

/// gate.ui_lazy_callers(): the simulation's calls per call site (UI_LAZY_CALLERS), nil when not accepted.
pub fn ui_lazy_callers(lua: &mut Lua) -> i32 {
    STATE.callers_text.with_mut(|out| {
        out[0] = 0;
        let answer = if c_api::accept_ui() != 0 { write_callers(&mut Row::begin(out)) } else { 0 };
        let n = c_api::status_done(CText::of(c"ui_lazy_callers"), out, answer);
        push_text_or_nil(lua, out, n)
    })
}

/// gate.ui_lazy_status(): the ui_lazy_status row, nil when not accepted.
pub fn ui_lazy_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let answer = if c_api::accept_ui() != 0 { write_status(&mut Row::begin(&mut out)) } else { 0 };
    let n = c_api::status_done(CText::of(c"ui_lazy_status"), &mut out, answer);
    push_text_or_nil(lua, &out, n)
}

/// gate.ui_lazy_row(i): UI_LAZY_ROW i, nil past the last.
pub fn ui_lazy_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; ROW_BYTES];
    let mut n = 0;
    if c_api::accept_ui() != 0 && math::isfinite(index) && is_index(index) {
        n = c_api::row_text(float::to_u64_c(index), &mut out);
    }
    push_text_or_nil(lua, &out, n)
}
