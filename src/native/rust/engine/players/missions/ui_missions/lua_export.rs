//! The gate.ui_missions_* functions the probe and the replay's Lua core call, on the UI thread: arming, a
//! captured conversation call, a mission event's apply, cue references, the receipt part, the rows, the status.
use x4::lua::Lua;
use x4::{Cell, Row, float, math};

use super::c_api::{self, EVENT_MAX, OP_CONVERSATION, OP_SIGNAL, PLAYER_SLOTS};
use super::events_verify::verify_event;
use super::managers_read::read_raw_offers;
use super::missions_apply::apply_mission;
use super::missions_arm;
use super::offers_log;
use super::references_encode::{encode_own, encode_reference};
use super::references_resolve::{Resolved, resolve_reference};
use super::rows_write::write_rows_text;
use super::sends_push;
use super::state::STATE;
use super::status_write::{write_frame_text, write_state, write_status};
use super::types::{C_START, RAW_OFFERS_MAX, REF};

/// gate.ui_missions_frame's buffer (C's `char out[96]`).
const FRAME_BYTES: usize = 96;
/// gate.ui_missions_state's buffer (C's `char out[128]`, and room for `offers_log`).
const STATE_BYTES: usize = 128 + 768;
/// gate.ui_missions_status's buffer (C's `char out[512]`).
const STATUS_BYTES: usize = 768;
/// gate.ui_missions_rows's buffer (C's `char out[2048]`).
const ROWS_BYTES: usize = 2048;
/// gate.ui_missions_run's answer text (C's `char what[128]`).
const WHAT_BYTES: usize = 128;
/// The longest decimal ID gate.ui_missions_cue_ref parses (C's `length < 21`).
const DECIMAL_MAX: usize = 20;

/// gate.ui_missions([offers]): 1, or 0 and the reason. After gate.ui_replay and gate.ui_guard with the families'
/// groups, before the first step. `offers` 1: a mission offer's interaction travels (native_gate_offer_monitor).
pub fn ui_missions(lua: &mut Lua) -> i32 {
    STATE.offer_monitor.set(i32::from(lua.number(1) == 1.0));
    let ok = c_api::accept_ui() != 0 && missions_arm::arm(Some(c_api::lua_tonumber));
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(STATE.why.get().bytes().expect("uimis_why"));
    2
}

/// gate.ui_missions_push(op, hex): a conversation call the Lua core captured, pushed as an event; 1 or 0.
/// Slot 1's always; another slot's start, and its owner's other calls, with conversation owners armed.
/// The third argument: the reference in hex of the mission or offer the call names, or nil. With dynamic sector loading
/// such a call goes out after the question who has it. The events family's calls (SignalObject 'accept') that name one
/// come here too.
pub fn ui_missions_push(lua: &mut Lua) -> i32 {
    let op = lua.number(1);
    if op == f64::from(OP_SIGNAL) {
        return push_signal(lua);
    }
    let text = lua.text(2);
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0u32;
    let mut why = c"ui_conversation";
    let slot = c_api::capture_slot();
    let ok = c_api::accept_ui() != 0
        && c_api::replay_armed() != 0
        && STATE.armed.is_set()
        && op == f64::from(OP_CONVERSATION)
        && (slot == 1 || c_api::conversation_owners() != 0)
        && text.is_some_and(|text| text.len() <= 2 * EVENT_MAX)
        && c_api::unhex(text, &mut data, &mut n)
        && match verify_event(slot, OP_CONVERSATION, &data[..n as usize]) {
            Ok(()) => true,
            Err(reason) => {
                why = reason;
                false
            }
        }
        && (slot == 1 || data[0] == C_START || c_api::owner_may(slot) != 0);
    if !ok {
        if c_api::replay_armed() != 0 {
            c_api::note_refusal(x4::CText::of(c"conversation"), x4::CText::of(why));
        }
        lua.push_number(0.0);
        return 1;
    }
    let sent = sends_push::send(OP_CONVERSATION, &data[..n as usize], named_reference(lua).as_ref());
    lua.push_flag(sent);
    1
}

/// ui_missions_push's third argument, None without one.
fn named_reference(lua: &Lua) -> Option<[u8; REF]> {
    let (mut reference, mut length) = ([0u8; REF], 0u32);
    let named = lua.text(3);
    (named.is_some() && c_api::unhex(named, &mut reference, &mut length) && length as usize == REF)
        .then_some(reference)
}

/// The events family's call with a mission's or offer's reference (ui_missions_push's third argument): 1 or 0.
/// Any slot's with missions per player, else slot 1's (gate.ui_replay_push's rule for the family).
fn push_signal(lua: &mut Lua) -> i32 {
    let text = lua.text(2);
    let (mut data, mut n) = ([0u8; EVENT_MAX], 0u32);
    let named = named_reference(lua);
    let sent = c_api::accept_ui() != 0
        && c_api::replay_armed() != 0
        && STATE.armed.is_set()
        && (c_api::capture_slot() == 1 || c_api::missions_per_player() != 0)
        && text.is_some_and(|text| text.len() <= 2 * EVENT_MAX)
        && c_api::unhex(text, &mut data, &mut n)
        && named.is_some()
        && sends_push::send(OP_SIGNAL, &data[..n as usize], named.as_ref());
    lua.push_flag(sent);
    1
}

/// gate.ui_missions_run(slot, hex, person): one mission event in the probe's frame, on every PC (person 1: the offer a
/// question names has its person here). 1 and X4's answer, or
/// 0 and why nothing ran. A reference that differs, or a bad decode, stops.
pub fn ui_missions_run(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let text = lua.text(2);
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0u32;
    let mut what = [0u8; WHAT_BYTES];
    what[..7].copy_from_slice(b"refused");
    let mut r = -1;
    if c_api::accept_ui() != 0
        && c_api::replay_armed() != 0
        && STATE.armed.is_set()
        && c_api::replaying() != 0
        && math::isfinite(slot)
        && math::floor(slot) == slot
        && slot >= 1.0
        && slot <= f64::from(PLAYER_SLOTS)
        && text.is_some()
        && c_api::unhex(text, &mut data, &mut n)
    {
        STATE.offer_person.set(lua.number(3) == 1.0);
        r = apply_mission(float::to_u32_c(slot), &data[..n as usize], &mut what);
    }
    let length = what.iter().position(|&b| b == 0).unwrap_or(WHAT_BYTES);
    if r < 0 {
        let mismatch = &what[..length] == b"ref_mismatch";
        c_api::async_fail(x4::CText::of(if mismatch { c"ui_ref_mismatch" } else { c"ui_missions" }));
    }
    lua.push_flag(r > 0);
    lua.push_text(&what[..length]);
    2
}

/// gate.ui_missions_cue_ref(decimal ID[, own]): an MD cue's reference in hex, nil when the ID names no cue. `own` 1: the
/// ID's own form, for this PC alone (is the cue still there); with dynamic sector loading only offers and missions have
/// the other, a name.
pub fn ui_missions_cue_ref(lua: &mut Lua) -> i32 {
    let own = lua.number(2) == 1.0;
    let text = lua.text(1);
    let id = match text {
        Some(text) if !text.is_empty() && text.len() <= DECIMAL_MAX => c_api::parse_decimal(text),
        _ => 0,
    };
    let mut reference = [0u8; REF];
    let encode = if own { encode_own } else { encode_reference };
    if c_api::accept_ui() == 0
        || c_api::replay_armed() == 0
        || !STATE.armed.is_set()
        || id == 0
        || !encode(&mut reference, id)
    {
        lua.push_nil();
        return 1;
    }
    let mut hex = [0u8; 2 * REF + 1];
    c_api::hex(&reference, &mut hex);
    lua.push_text(&hex[..2 * REF]);
    1
}

/// gate.ui_missions_cue_resolve(hex): the decimal ID, or nil and 'gone' (the same on every PC); nil and
/// 'mismatch' stops the session.
pub fn ui_missions_cue_resolve(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let mut reference = [0u8; REF];
    let mut n = 0u32;
    let mut id = 0u64;
    if c_api::accept_ui() == 0
        || c_api::replay_armed() == 0
        || !STATE.armed.is_set()
        || !c_api::unhex(text, &mut reference, &mut n)
        || n as usize != REF
    {
        lua.push_nil();
        lua.push_text(b"encoding");
        return 2;
    }
    match resolve_reference(&reference, &mut id) {
        Resolved::Mismatch => {
            c_api::async_fail(x4::CText::of(c"ui_ref_mismatch"));
            lua.push_nil();
            lua.push_text(b"mismatch");
            2
        }
        Resolved::Gone => {
            c_api::stale_bump();
            lua.push_nil();
            lua.push_text(b"gone");
            2
        }
        Resolved::Same => {
            let mut decimal = [0u8; 24];
            let m = {
                let mut row = Row::begin(&mut decimal);
                row.append_u64(id);
                row.length()
            };
            lua.push_text(&decimal[..m as usize]);
            1
        }
    }
}

/// Pushes `out`'s first `n` bytes, nil when `n` is 0 (the four text methods' answer).
fn push_text_or_nil(lua: &mut Lua, out: &[u8], n: i32) -> i32 {
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.ui_missions_frame(): this step's part of the receipt, nil when not armed.
pub fn ui_missions_frame(lua: &mut Lua) -> i32 {
    let mut out = [0u8; FRAME_BYTES];
    let n = if c_api::accept_ui() != 0 && STATE.armed.is_set() { write_frame_text(&mut out) } else { 0 };
    push_text_or_nil(lua, &out, n)
}

/// gate.ui_missions_state(): the managers' counts and which offers they are, a row only (not in the receipt).
pub fn ui_missions_state(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATE_BYTES];
    let n = if c_api::accept_ui() != 0 && STATE.armed.is_set() {
        let n = write_state(&mut Row::begin(&mut out));
        offers_log::append(&mut out, n)
    } else {
        0
    };
    push_text_or_nil(lua, &out, n)
}

/// gate.ui_missions_status(): the status row.
pub fn ui_missions_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let n = if c_api::accept_ui() != 0 { write_status(&mut Row::begin(&mut out)) } else { 0 };
    push_text_or_nil(lua, &out, n)
}

/// gate.ui_missions_rows(): what the guard's hook captured since the last call, nil when nothing.
pub fn ui_missions_rows(lua: &mut Lua) -> i32 {
    let mut out = [0u8; ROWS_BYTES];
    let armed = c_api::accept_ui() != 0 && STATE.armed.is_set();
    if armed {
        sends_push::step(); // the probe asks for the rows once a step
    }
    let n = if armed { write_rows_text(&mut out) } else { 0 };
    push_text_or_nil(lua, &out, n)
}

/// Static staging buffer for gate.raw_mission_offers (UI thread only; C's `static uint64_t ids[4096]`).
static RAW_OFFERS_BUF: Cell<[u64; RAW_OFFERS_MAX]> = Cell::new([0; RAW_OFFERS_MAX]);

/// gate.raw_mission_offers(): Lua array of decimal offer IDs read directly from
/// UIMIS_MISSION_MANAGER + UIMIS_OFFERS (unfiltered by player/scope/discovery); nil when unreadable.
pub fn raw_mission_offers(lua: &mut Lua) -> i32 {
    let n = if c_api::accept_ui() != 0 && Lua::has_set_index() {
        RAW_OFFERS_BUF.with_mut(read_raw_offers)
    } else {
        -1
    };
    if n < 0 {
        lua.push_nil();
        return 1;
    }
    lua.new_table(n, 0);
    for i in 0..n as usize {
        let id = RAW_OFFERS_BUF.at(i);
        let mut decimal = [0u8; 24];
        let m = {
            let mut row = Row::begin(&mut decimal);
            row.append_u64(id);
            row.length()
        };
        lua.push_text(&decimal[..m as usize]);
        lua.set_index(-2, i as i32 + 1);
    }
    1
}
