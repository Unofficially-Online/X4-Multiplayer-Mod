//! The Lua methods gate.ui_trade*: the probe checks the pins at arming; the UI replay's Lua cores for trade,
//! build and inventory (tools/dev/native_gate_ui_*_core.lua) run events, open and close the faction scope, make
//! pool factions' accounts and read the rows.
use x4::lua::Lua;
use x4::{Ordering, Row, math};

use super::account_write::account_ensure;
use super::c_api;
use super::events_apply::run;
use super::events_decode::{length, subject};
use super::factions_read::{balance, company_keep, ship_given, slot_faction};
use super::pins_verify::pins;
use super::scope_write::{scope_enter, scope_leave};
use super::stage_set::wanted;
use super::state::STATE;
use super::status_write::{frame_text, status};
use super::types::{Balance, EVENT_MAX, PLAYER_SLOTS};

/// A Lua number that is a slot 1..N (C's isfinite, floor, range checks in their order).
fn slot_of(slot: f64) -> Option<u32> {
    (slot.is_finite() && math::floor(slot) == slot && slot >= 1.0 && slot <= f64::from(PLAYER_SLOTS))
        .then(|| x4::float::to_u32_c(slot))
}

/// gate.ui_trade_pins(): 1, or 0 and the first entry or pinned function that differs from the pinned build.
pub fn ui_trade_pins(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0 && pins();
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    let mut why = [0u8; 32];
    let mut row = Row::begin(&mut why);
    row.append_text("pins_ui_trade:").append_hex(c_api::pin_failed_rva());
    let length = row.finish();
    lua.push_text(&why[..length]);
    2
}

/// gate.ui_trade_run(slot, hex): one FFI event in the probe's frame, every client, during the apply. 1 and what
/// ran, or 0 and why nothing ran, the same everywhere; decode errors and identities that differ stop the replay.
pub fn ui_trade_run(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let text = lua.text(2);
    let mut data = [0u8; EVENT_MAX];
    let mut what = [0u8; 96];
    what[..7].copy_from_slice(b"refused");
    let mut result = -1;
    if c_api::accept_ui() != 0
        && wanted()
        && c_api::replaying() != 0
        && let Some(slot) = slot_of(slot)
        && let Some(text) = text
        && let Some(n) = c_api::unhex(text, &mut data)
    {
        let mut row = Row::begin(&mut what);
        result = run(slot, &data, n, &mut row);
        row.finish();
    }
    let length = what.iter().position(|&b| b == 0).unwrap_or(what.len());
    if result < 0 {
        let mismatch = &what[..length] == b"ref_mismatch";
        c_api::async_fail(if mismatch { c"ui_ref_mismatch" } else { c"ui_trade" });
    }
    lua.push_flag(result > 0);
    lua.push_text(&what[..length]);
    2
}

/// gate.ui_trade_subject(hex): an FFI event's subject as a decimal runtime ID; else nil and 'gone' (the same
/// everywhere), or nil and 'mismatch' or 'decode', which stop.
pub fn ui_trade_subject(lua: &mut Lua) -> i32 {
    let text = lua.text(1);
    let mut data = [0u8; EVENT_MAX];
    if c_api::accept_ui() == 0 || !wanted() {
        lua.push_nil();
        lua.push_text(b"off");
        return 2;
    }
    let decoded = text.and_then(|text| c_api::unhex(text, &mut data)).filter(|&n| length(&data, n) == n);
    let Some(n) = decoded else {
        c_api::async_fail(c"ui_trade");
        lua.push_nil();
        lua.push_text(b"decode");
        return 2;
    };
    let mut runtime = 0u64;
    let resolved = subject(&data, n, &mut runtime);
    if resolved == 1 {
        let mut decimal = [0u8; 24];
        let mut row = Row::begin(&mut decimal);
        row.append_u64(runtime);
        let length = row.finish();
        lua.push_text(&decimal[..length]);
        return 1;
    }
    lua.push_nil();
    if resolved == 0 {
        STATE.counters.skipped.fetch_add(1, Ordering::SeqCst);
        lua.push_text(b"gone");
        return 2;
    }
    c_api::async_fail(c"ui_ref_mismatch");
    lua.push_text(b"mismatch");
    2
}

/// gate.ui_trade_scope(slot): open slot k's faction scope around a Lua-run trade call during the apply. 1 opened,
/// 0 not needed, -1 refused.
pub fn ui_trade_scope(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let opened = if c_api::accept_ui() != 0 && wanted() { slot_of(slot).map_or(-1, scope_enter) } else { -1 };
    lua.push_number(f64::from(opened));
    1
}

/// gate.ui_trade_scope_end(): close it; 0 when g_PlayerFaction changed inside (UIREP_STOP_REASON).
pub fn ui_trade_scope_end(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() == 0 || scope_leave();
    if !ok {
        c_api::async_fail(c"ui_trade_scope");
    }
    lua.push_flag(ok);
    1
}

/// gate.ui_trade_money(slot): the balance of slot k's faction account in cents, a read; nil without a faction or
/// account.
pub fn ui_trade_money(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let faction =
        if c_api::accept_ui() != 0 && wanted() { slot_of(slot).and_then(slot_faction) } else { None };
    match faction.map(balance) {
        Some(Balance::Cents(cents)) => lua.push_number(cents as f64),
        _ => lua.push_nil(),
    }
    1
}

/// gate.ui_trade_account(slot): give slot k's faction its own account when it has none, for pool factions. 1
/// made, 0 it had one, nil and a reason when refused.
pub fn ui_trade_account(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let made =
        if c_api::accept_ui() != 0 && wanted() { slot_of(slot).map_or(-1, account_ensure) } else { -1 };
    if made < 0 {
        lua.push_nil();
        lua.push_text(b"refused");
        return 2;
    }
    lua.push_number(f64::from(made));
    1
}

/// gate.ui_trade_company(slot, id): the slot's company is this one from now on; id '': none settled. 1, or 0 when refused.
pub fn ui_trade_company(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ready = c_api::accept_ui() != 0 && wanted();
    let kept = match (slot_of(slot), lua.text(2)) {
        (Some(slot), Some(id)) if ready => company_keep(slot, id),
        _ => false,
    };
    lua.push_flag(kept);
    1
}

/// gate.ui_trade_given(slot): 1 when the ship the slot flew last is another player's company's now (ship_given), else 0.
pub fn ui_trade_given(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ready = c_api::accept_ui() != 0 && wanted();
    let given = slot_of(slot).is_some_and(|slot| {
        let runtime = if ready && slot <= c_api::slot_count() { c_api::slot_runtime(slot) } else { 0 };
        runtime != 0 && ship_given(slot, c_api::component_of(runtime))
    });
    lua.push_flag(given);
    1
}

/// Push a row written by `write` (nil when off or empty): gate.ui_trade_frame and gate.ui_trade_status.
fn push_row(lua: &mut Lua, write: fn(&mut Row<'_>)) {
    let mut out = [0u8; 512];
    let mut n = 0;
    if c_api::accept_ui() != 0 && wanted() {
        let mut row = Row::begin(&mut out);
        write(&mut row);
        n = row.end() as usize;
    }
    if n != 0 {
        lua.push_text(&out[..n]);
    } else {
        lua.push_nil();
    }
}

/// gate.ui_trade_frame(): the UI_TRADE_FRAME row, nil when off.
pub fn ui_trade_frame(lua: &mut Lua) -> i32 {
    push_row(lua, frame_text);
    1
}

/// gate.ui_trade_status(): the UI_TRADE_STATUS row, nil when off.
pub fn ui_trade_status(lua: &mut Lua) -> i32 {
    push_row(lua, status);
    1
}
