//! The gate's hit, pilot fire and input section methods. Budgets are in hex characters.
use x4::lua::Lua;
use x4::{Row, float, gate};

use super::super::hit_claims::{MUX_MAX_BYTES, Policy};
use super::types::{PILOTS, RECEIPT_BYTES, WIRE};
use super::{c_api, claims_apply, claims_encode, sites_install, status_write};

/// Pilot fire records the trigger bit.
pub const RECORD: i32 = 1;
/// Pilot fire uses the scripted bursts.
pub const SCRIPT: i32 = 2;

/// Decode one lower-case digit, rejecting uppercase and embedded NUL.
fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Missing and empty sections are equivalent. Enforce the budget before reading any digit.
fn decode(lua: &Lua, index: i32, out: &mut [u8]) -> Option<usize> {
    let text = lua.text(index).unwrap_or_default();
    if !text.len().is_multiple_of(2) || text.len() / 2 > out.len() {
        return None;
    }
    for (pair, byte) in text.chunks_exact(2).zip(out) {
        *byte = (digit(pair[0])? << 4) | digit(pair[1])?;
    }
    Some(text.len() / 2)
}

/// Encode at most one blob into Lua's length-delimited string.
fn push_hex(lua: &mut Lua, bytes: &[u8]) {
    let digits = b"0123456789abcdef";
    let mut text = [0; 2 * MUX_MAX_BYTES + 2];
    let n = bytes.len().min(MUX_MAX_BYTES);
    for (i, byte) in bytes[..n].iter().enumerate() {
        text[2 * i] = digits[(byte >> 4) as usize];
        text[2 * i + 1] = digits[(byte & 15) as usize];
    }
    lua.push_text(&text[..2 * n]);
}

/// A receipt or status row returns nil when its writer answers zero.
fn push_result(lua: &mut Lua, out: &[u8], length: i32) -> i32 {
    if length != 0 {
        lua.push_text(&out[..length as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// Arm only a recognized policy with pilot inputs provided by the wire.
pub fn arm(lua: &mut Lua) -> i32 {
    let name = lua.text(1).unwrap_or_default().split(|b| *b == 0).next().unwrap_or_default();
    let policy = if name == b"shooter" {
        Policy::SHOOTER.0
    } else if name == b"victim" {
        Policy::VICTIM.0
    } else if name == b"first" {
        Policy::FIRST.0
    } else {
        0
    };
    lua.push_flag(
        policy != 0 && gate::accept_frame_thread() && c_api::source() == WIRE && sites_install::arm(policy),
    );
    1
}

/// Admission and resolution both run only during phase three.
fn in_phase() -> bool {
    gate::accept_frame_thread() && gate::active() && gate::boot_phase() == 3
}

/// Reject empty claims before invoking the staging path or its refusal counter.
pub fn admit(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let mut payload = [0; MUX_MAX_BYTES];
    let accepted = in_phase()
        && slot.is_finite()
        && float::floor(slot) == slot
        && (1.0..=f64::from(PILOTS)).contains(&slot)
        && decode(lua, 2, &mut payload).is_some_and(|n| {
            let input = c_api::Input::new(&payload[..n]);
            n != 0 && claims_encode::admit(float::to_u32_c(slot), input, gate::tick())
        });
    lua.push_flag(accepted);
    1
}

/// Compare to the double representation of the issued tick before converting back to u64.
fn current(tick: f64) -> bool {
    tick.is_finite() && float::floor(tick) == tick && tick == gate::tick() as f64
}

/// Resolve an exact current tick and return its complete receipt.
pub fn resolve(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let mut out = [0; RECEIPT_BYTES];
    let mut length = 0;
    if in_phase() && current(tick) {
        let tick = float::to_u64_c(tick);
        if let Some(report) = claims_apply::resolve(tick) {
            length = status_write::receipt(&mut Row::begin(&mut out), tick, &report);
        }
    }
    push_result(lua, &out, length)
}

/// Convert an optional character budget to whole bytes after clamping huge finite requests.
fn budget(lua: &Lua) -> Option<usize> {
    if lua.text(2).is_none() {
        return Some(MUX_MAX_BYTES);
    }
    let value = lua.number(2);
    if !value.is_finite() || value < 0.0 || float::floor(value) != value {
        return None;
    }
    if value / 2.0 < MUX_MAX_BYTES as f64 {
        Some(float::to_u64_c(value) as usize / 2)
    } else {
        Some(MUX_MAX_BYTES)
    }
}

/// Proposals use the issued tick without the admission phase guard.
pub fn propose(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let mut payload = [0; MUX_MAX_BYTES];
    let mut length = 0;
    if let Some(size) = budget(lua)
        && gate::accept_frame_thread()
        && gate::active()
        && current(tick)
        && claims_encode::proposal(
            float::to_u64_c(tick),
            c_api::Output::new(&mut payload[..size], &mut length),
        )
        && length != 0
    {
        push_hex(lua, &payload[..length]);
    } else {
        lua.push_nil();
    }
    1
}

/// Finalize the row even for a rejected UI call.
pub fn status(lua: &mut Lua) -> i32 {
    lua.push_status_row(c"hit_claims_status", &mut [0; 2048], |row| {
        if gate::accept_frame_thread() { status_write::status(row) } else { 0 }
    });
    1
}

/// Slot masks use one bit per pilot, with zero selecting all slots in script mode.
fn valid_mask(mask: f64) -> bool {
    mask.is_finite() && mask >= 0.0 && mask < f64::from(1_u32 << PILOTS) && float::floor(mask) == mask
}

/// Set the script mask only after arming the chosen fire mode.
pub fn fire(lua: &mut Lua) -> i32 {
    let mode = lua.text(1).unwrap_or_default().split(|b| *b == 0).next().unwrap_or_default();
    let kind = if mode == b"record" {
        RECORD
    } else if mode == b"script" {
        SCRIPT
    } else {
        0
    };
    let slots = lua.number(2);
    let both = lua.number(3);
    let ok = kind != 0 && valid_mask(slots) && gate::accept_frame_thread() && c_api::fire_arm(kind) != 0;
    if ok {
        c_api::set_script(float::to_u32_c(slots));
        c_api::set_both(i32::from(both == 1.0));
    }
    lua.push_flag(ok);
    1
}

/// Keep the selected slots under stock control in a test.
pub fn stock(lua: &mut Lua) -> i32 {
    let mask = lua.number(1);
    let ok = gate::accept_frame_thread() && valid_mask(mask);
    if ok {
        c_api::set_stock(float::to_u32_c(mask));
    }
    lua.push_flag(ok);
    1
}

/// Return the frame receipt only in an active, armed session.
pub fn frame(lua: &mut Lua) -> i32 {
    let mut out = [0; 96];
    let mut length = 0;
    if gate::accept_frame_thread() && c_api::fire_armed() != 0 && gate::active() {
        length = c_api::frame_text(&mut out);
    }
    push_result(lua, &out, length)
}

/// The gun list is available before the session becomes active.
pub fn guns(lua: &mut Lua) -> i32 {
    let mut out = [0; 1024];
    let mut length = 0;
    if gate::accept_frame_thread() && c_api::fire_armed() != 0 {
        length = c_api::guns_text(&mut out);
    }
    push_result(lua, &out, length)
}

/// Pilot fire uses the same gate finalizer as hit claims.
pub fn fire_status(lua: &mut Lua) -> i32 {
    let mut out = [0; 4096];
    let length = c_api::fire_status(&mut out);
    push_result(lua, &out, length)
}

/// Return the two Lua values used for a malformed or oversized input.
fn failure(lua: &mut Lua, why: &[u8]) -> i32 {
    lua.push_nil();
    lua.push_text(why);
    2
}

/// Combine the three optional sections in pilot, hit and order sequence.
pub fn mux(lua: &mut Lua) -> i32 {
    let mut parts = [[0; MUX_MAX_BYTES]; 3];
    let mut lengths = [0; 3];
    for (i, part) in parts.iter_mut().enumerate() {
        let Some(n) = decode(lua, i as i32 + 1, part) else {
            return failure(lua, b"encoding");
        };
        lengths[i] = n;
    }
    if lengths == [0; 3] {
        lua.push_text(b"");
        return 1;
    }
    let mut blob = [0; MUX_MAX_BYTES];
    let n = c_api::mux(&parts, lengths, &mut blob);
    if n == 0 {
        return failure(lua, b"too_long");
    }
    push_hex(lua, &blob[..n]);
    1
}

/// Accept one extra decoded byte so the mux decoder can supply its own length error.
pub fn split(lua: &mut Lua) -> i32 {
    let mut blob = [0; MUX_MAX_BYTES + 1];
    let Some(n) = decode(lua, 1, &mut blob) else {
        return failure(lua, b"encoding");
    };
    match c_api::split(&blob[..n]) {
        Err(why) => failure(lua, why),
        Ok(parts) => {
            for part in parts {
                push_hex(lua, part);
            }
            3
        }
    }
}
