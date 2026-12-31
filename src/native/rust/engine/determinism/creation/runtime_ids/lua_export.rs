//! gate.saved_identity, gate.runtime_ids and its arming calls, the status and row methods.
use x4::float::{to_u32_c, to_u64_c};
use x4::lua::Lua;
use x4::{Ordering, Row};

use super::c_api;
use super::session_arm;
use super::state::STATE;
use super::status_write;
use super::types::{BASE_MAX, CALLERS};
use crate::determinism::creation::own_numbers;

/// The largest integer a double holds exactly (2^53): row indexes stay below it.
const EXACT_INDEX_LIMIT: f64 = 9_007_199_254_740_992.0;
/// The digits of a runtime ID in hex.
const ID_HEX_DIGITS: i32 = 16;

/// Whether `value` is a whole number in [0, limit).
fn whole_below(value: f64, limit: f64) -> bool {
    value.is_finite() && value >= 0.0 && value < limit && x4::math::floor(value) == value
}

/// `value` as 16 hex digits into `out`; the length.
fn hex16(value: u64, out: &mut [u8]) -> usize {
    let mut row = Row::continue_at(out);
    row.append_hex_u64_digits(value, ID_HEX_DIGITS);
    row.length() as usize
}

/// Push `out[..n]`, or nil when n is 0.
fn push_answer(lua: &mut Lua, out: &[u8], n: i32) {
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
}

/// gate.saved_identity(runtime ID in decimal): the saved ID as 16 hex, zeros when none.
pub fn saved_identity(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let Some(text) = text.filter(|text| !text.is_empty() && text.len() <= 20 && c_api::accept_ui() != 0)
    else {
        lua.push_nil();
        return 1;
    };
    let mut runtime = 0u64;
    for &byte in text {
        // C's (unsigned)(c - '0') > 9 holds exactly for a byte that is not an ASCII digit.
        if !byte.is_ascii_digit() {
            lua.push_nil();
            return 1;
        }
        let digit = u64::from(byte - b'0');
        if runtime > (u64::MAX - digit) / 10 {
            lua.push_nil();
            return 1;
        }
        runtime = runtime * 10 + digit;
    }
    let mut out = [0u8; 17];
    hex16(c_api::world_identity_lookup(runtime), &mut out);
    lua.push_text(&out[..ID_HEX_DIGITS as usize]);
    1
}

/// gate.runtime_ids(base): right before LoadGame; base 0 observes.
pub fn runtime_ids(lua: &mut Lua) -> i32 {
    let base = lua.number(1);
    let valid =
        base.is_finite() && base >= 0.0 && base <= f64::from(BASE_MAX) && x4::math::floor(base) == base;
    lua.push_flag(valid && session_arm::arm(to_u32_c(base)));
    1
}

/// gate.runtime_ids_limit(after): lower the shared limit for a long-session test.
pub fn runtime_ids_limit(lua: &mut Lua) -> i32 {
    let after = lua.number(1);
    let valid = c_api::accept_ui() != 0 && whole_below(after, f64::from(super::usage::LIMIT) + 1.0);
    lua.push_flag(valid && super::usage::set_limit(to_u32_c(after)));
    1
}

/// gate.runtime_ids_local(): right after runtime_ids with a base.
pub fn runtime_ids_local(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() != 0 && session_arm::local_arm());
    1
}

/// gate.runtime_ids_ui_elements(): right after runtime_ids_local.
pub fn runtime_ids_ui_elements(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() != 0 && session_arm::ui_elements_arm());
    1
}

/// gate.runtime_ids_ui_elements_status(): on, allocations and misses of the UI element rule;
/// the numbers the UI's own listeners and the display's maps of space took in the load.
pub fn runtime_ids_ui_elements_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 192];
    lua.push_status_row(c"runtime_ids_ui_elements_status", &mut out, |row| {
        row.int("on", STATE.ui_elements_on.get());
        row.i64("allocs", STATE.ui_element_allocs.load(Ordering::SeqCst));
        row.i64("misses", STATE.ui_element_misses.load(Ordering::SeqCst));
        row.i64("load_calls", STATE.load_ui_calls.load(Ordering::SeqCst));
        row.i64("load_maps", STATE.load_maps.load(Ordering::SeqCst));
        row.length()
    });
    1
}

/// gate.runtime_ids_status(): the RUNTIME_IDS row.
pub fn runtime_ids_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1200];
    lua.push_status_row(c"runtime_ids_status", &mut out, |row| {
        if c_api::accept_ui() != 0 {
            status_write::status(row);
            row.end()
        } else {
            0
        }
    });
    1
}

/// gate.runtime_ids_word(): the next ID as 16 hex, and what `own_numbers::step_word` has to say; nil while runtime IDs are off.
pub fn runtime_ids_word(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 48];
    let n = if c_api::accept_ui() != 0 && STATE.mode.get() != 0 {
        let mut row = Row::continue_at(&mut out);
        row.append_hex_u64_digits(STATE.next_id.get(), ID_HEX_DIGITS);
        own_numbers::step_word(&mut row);
        row.length()
    } else {
        0
    };
    push_answer(lua, &out, n as i32);
    1
}

/// gate.runtime_ids_map_row(): the RUNTIME_IDS_MAP row once sealed.
pub fn runtime_ids_map_row(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 640];
    let n = if c_api::accept_ui() != 0 && STATE.sealed.get() != 0 {
        let mut row = Row::begin(&mut out);
        status_write::map_row(&mut row);
        row.end()
    } else {
        0
    };
    push_answer(lua, &out, n);
    1
}

/// gate.runtime_ids_caller_row(i): RUNTIME_IDS_CALLER i.
pub fn runtime_ids_caller_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 512];
    let mut n = 0;
    let found = if c_api::accept_ui() != 0 && whole_below(index, CALLERS as f64) {
        status_write::caller_find(to_u32_c(index))
    } else {
        None
    };
    if let Some((found, late)) = found {
        let mut row = Row::begin(&mut out);
        status_write::caller_fields(&mut row, &found, late);
        n = row.end();
    }
    push_answer(lua, &out, n);
    1
}

/// gate.runtime_ids_rows(): native_gate_runtime_ids_rows, with a base set, before the seal.
pub fn runtime_ids_rows(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() != 0 && session_arm::rows_arm());
    1
}

/// gate.runtime_ids_row(i): RUNTIME_IDS_ROW i.
pub fn runtime_ids_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 1024];
    let mut n = 0;
    if c_api::accept_ui() != 0 && whole_below(index, EXACT_INDEX_LIMIT) {
        let mut row = Row::begin(&mut out);
        n = status_write::tick_row(to_u64_c(index), &mut row);
    }
    push_answer(lua, &out, n);
    1
}

/// gate.runtime_ids_removes(): the removal rows.
pub fn runtime_ids_removes(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() != 0 && session_arm::removes_arm());
    1
}

/// gate.runtime_ids_remove_row(i): RUNTIME_IDS_REMOVE i.
pub fn runtime_ids_remove_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 512];
    let mut n = 0;
    if c_api::accept_ui() != 0 && whole_below(index, EXACT_INDEX_LIMIT) {
        let mut row = Row::begin(&mut out);
        n = status_write::remove_row(to_u64_c(index), &mut row);
    }
    push_answer(lua, &out, n);
    1
}
