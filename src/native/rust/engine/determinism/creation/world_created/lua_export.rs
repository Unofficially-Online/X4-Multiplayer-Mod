//! gate.runtime_of, the arming calls created_identities, portable_created and created_load, their status and
//! rows, and the lookups created_identity and created_runtime (C's world_created_lua.h).
use x4::float::to_u64_c;
use x4::lua::Lua;
use x4::{Row, math};

use super::c_api;
use super::live_find::{lookup, runtime_of};
use super::session_arm;
use super::state::STATE;
use super::status_write;
use super::types::CREATED_BIT;
use crate::determinism::creation::own_numbers;
use crate::determinism::flight::dock_pause;
use crate::determinism::flight::spline_phase::long_waits;
use crate::determinism::scripts::radar::target_asks;

/// The largest integer a double holds exactly (2^53): row indexes and stack minimums stay below it.
const EXACT_LIMIT: f64 = 9_007_199_254_740_992.0;
/// The digits of an ID in hex.
const HEX_DIGITS: usize = 16;
/// A decimal runtime ID's digits at most.
const DECIMAL_DIGITS: usize = 20;
/// The status method's buffer (C's `char out[4096]`).
const STATUS_BYTES: usize = 4096;
/// The row method's buffer (C's `char out[256]`).
const ROW_BYTES: usize = 256;

/// 16 lower-case hex digits as a number; None for any other text (C's loops of lua_runtime_of and
/// lua_created_runtime).
fn hex16(text: Option<&[u8]>) -> Option<u64> {
    let text = text.filter(|text| text.len() == HEX_DIGITS)?;
    let mut value = 0u64;
    for &c in text {
        let digit = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => return None,
        };
        value = (value << 4) | u64::from(digit);
    }
    Some(value)
}

/// Push `value` as 16 hex digits (C's "%016llx").
fn push_hex16(lua: &mut Lua, value: u64) {
    let mut out = [0u8; HEX_DIGITS + 1];
    let mut row = Row::continue_at(&mut out);
    row.append_hex_u64_digits(value, HEX_DIGITS as i32);
    lua.push_text(&out[..HEX_DIGITS]);
}

/// gate.runtime_of(key): this client's runtime ID (16 hex) of a portable key, or nil. A key with bit 63 is a
/// created ID; another the import table's (lua_runtime_of).
pub fn runtime_of_key(lua: &mut Lua) -> i32 {
    let Some(key) = hex16(lua.text(1)) else {
        lua.push_nil();
        return 1;
    };
    let mut runtime = 0;
    if key & CREATED_BIT != 0 {
        runtime = runtime_of(key);
    } else if key != 0 {
        runtime = c_api::world_identity_runtime_of(key);
    }
    if runtime == 0 {
        lua.push_nil();
        return 1;
    }
    push_hex16(lua, runtime);
    1
}

/// gate.created_identities(rows): before loading; rows 1 also keeps the CREATED_ROW ring.
pub fn created_identities(lua: &mut Lua) -> i32 {
    let rows = lua.number(1);
    lua.push_flag((rows == 0.0 || rows == 1.0) && session_arm::arm(rows == 1.0));
    1
}

/// gate.portable_created(): after created_identities, before loading.
pub fn portable_created(lua: &mut Lua) -> i32 {
    lua.push_flag(session_arm::portable_arm());
    1
}

/// gate.created_load([min]): after created_identities, before loading; min (diagnostic) is the lowest runtime ID
/// that records its call stack.
pub fn created_load(lua: &mut Lua) -> i32 {
    let min = lua.number(1);
    let mut ok = session_arm::load_arm();
    if ok && (1.0..EXACT_LIMIT).contains(&min) {
        STATE.stack_sink.set(c_api::crash_note_sink());
        if !session_arm::load_stacks_arm(to_u64_c(min)) {
            ok = false;
        }
    }
    lua.push_flag(ok);
    1
}

/// gate.created_identities_status(): the CREATED status row, or nil; with 1 the row of X4's lists of numbers,
/// with 3 the row of what the scripts are told of their targets, with 4 that of the ships without a way to a dock,
/// with 5 that of the steps that stood for the route calculator.
pub fn created_identities_status(lua: &mut Lua) -> i32 {
    if lua.number(1) == 1.0 {
        return own_numbers::lua_status(lua);
    }
    if lua.number(1) == 3.0 {
        return target_asks::lua_status(lua);
    }
    if lua.number(1) == 4.0 {
        return dock_pause::lua_status(lua);
    }
    if lua.number(1) == 5.0 {
        return long_waits::lua_status(lua);
    }
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_row(c"created_identities_status", &mut out, |row| {
        if c_api::accept_ui() != 0 {
            status_write::status(row);
            row.end()
        } else {
            0
        }
    });
    1
}

/// gate.created_row(index): one CREATED_ROW row by absolute index, or nil.
pub fn created_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; ROW_BYTES];
    let mut n = 0;
    if c_api::accept_ui() != 0
        && index.is_finite()
        && (0.0..EXACT_LIMIT).contains(&index)
        && math::floor(index) == index
    {
        let index = to_u64_c(index);
        if let Some(cursor) = status_write::row_ready(index) {
            let mut row = Row::begin(&mut out);
            status_write::row_fields(index, cursor, &mut row);
            n = row.end();
        }
    }
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.created_identity(runtime ID in decimal, as ConvertIDTo64Bit): the created ID as 16 hex, zeros when none.
pub fn created_identity(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let Some(text) =
        text.filter(|text| !text.is_empty() && text.len() <= DECIMAL_DIGITS && c_api::accept_ui() != 0)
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
    push_hex16(lua, lookup(runtime));
    1
}

/// gate.created_runtime(created ID as 16 hex): the live runtime ID in decimal, or nil.
pub fn created_runtime(lua: &mut Lua) -> i32 {
    let text = lua.text(1).filter(|text| text.len() == HEX_DIGITS);
    if text.is_none() || c_api::accept_ui() == 0 {
        lua.push_nil();
        return 1;
    }
    let Some(id) = hex16(text) else {
        lua.push_nil();
        return 1;
    };
    let runtime = runtime_of(id);
    if runtime == 0 {
        lua.push_nil();
        return 1;
    }
    let mut out = [0u8; DECIMAL_DIGITS + 1];
    let mut row = Row::continue_at(&mut out);
    row.append_u64(runtime);
    let n = row.length() as usize;
    lua.push_text(&out[..n]);
    1
}
