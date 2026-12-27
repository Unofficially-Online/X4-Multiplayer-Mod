//! The Lua methods of pilot death (C's pilot_death/pilot_death_lua.h; core/gate.c's method list, UI thread):
//! the arming of the shared listeners, chains and kinds, the autopilot's hand-over and the ship computer; the
//! death and the suit; MD's answers for a slot's new ship and suit, the chat's death causes, test calls and
//! the PILOT_DEATH_STATUS row.
use core::ptr;

use x4::CText;
use x4::float::{to_i32_c, to_u32_c, to_u64_c};
use x4::lua::Lua;
use x4::math::floor;

use super::status_write::status;
use super::types::{PLAYER_SLOTS, STATUS_BYTES, SUIT_ID, SUIT_TEXT_BYTES, TICK_MAX};
use super::{airlock, arm, c_api, cause_note};
use crate::players::slots::ship_lost;

/// Runtime IDs from 2^53 on are no exact Lua number.
const EXACT_IDS: u64 = 1 << 53;

/// `p_lua_tonumber(L, 1) == 1.0 && accept_ui() && arm()`, in C's order (arm only when the rest held).
fn armed_by(lua: &Lua, arm: impl FnOnce() -> bool) -> bool {
    lua.number(1) == 1.0 && c_api::accept_ui() != 0 && arm()
}

/// A whole number from `low` to PILOT_SLOTS (C's `isfinite(slot) && floor(slot) == slot && slot >= low &&
/// slot <= PILOT_SLOTS`).
fn slot_of(value: f64, low: f64) -> Option<u32> {
    let top = f64::from(PLAYER_SLOTS);
    let whole = value.is_finite() && floor(value) == value && value >= low && value <= top;
    whole.then_some(to_u32_c(value))
}

/// gate.shared_listeners(1): scripts nobody owns hear every player; 1 armed.
pub fn shared_listeners(lua: &mut Lua) -> i32 {
    let ok = armed_by(lua, || c_api::forward_arm() != 0);
    lua.push_flag(ok);
    1
}

/// gate.autopilot_handover(1): with pilot travel, an autopilot's stop hands the ship back to manual flight.
pub fn autopilot_handover(lua: &mut Lua) -> i32 {
    let ok = armed_by(lua, || c_api::handover_arm() != 0);
    lua.push_flag(ok);
    1
}

/// gate.shared_chains(1): what slot k's forwarded event starts is slot k's (after gate.shared_listeners(1)).
pub fn shared_chains(lua: &mut Lua) -> i32 {
    let ok = armed_by(lua, || c_api::chains_arm() != 0);
    lua.push_flag(ok);
    1
}

/// gate.shared_kinds(1): the four kinds X4 posts at once on a slot's player, and event.object; a refusal also
/// answers why.
pub fn shared_kinds(lua: &mut Lua) -> i32 {
    let ok = armed_by(lua, || c_api::kinds_arm() != 0);
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(c_api::kinds_why().bytes().unwrap_or_default());
    2
}

/// gate.computer_forward(1): a slot's ship computer's autopilot signals also reach the cues nobody owns on
/// player 1's computer, in that slot's scope.
pub fn computer_forward(lua: &mut Lua) -> i32 {
    let ok = armed_by(lua, || c_api::computer_arm() != 0);
    lua.push_flag(ok);
    1
}

/// gate.pilot_death(delay, suit): a ship's death does not end the session (delay: ticks to a new ship, 0 none;
/// suit 1 a suit, 3 without the eject's later steps, + 4 the stay: no new ship). 1, or 0 and the reason.
pub fn pilot_death(lua: &mut Lua) -> i32 {
    let (delay, suit) = (lua.number(1), lua.number(2));
    c_api::arm_refuse(CText::of(c"arguments"));
    let known = [0.0, 1.0, 3.0, 5.0, 7.0].contains(&suit);
    if !delay.is_finite() || delay < 0.0 || floor(delay) != delay || !known {
        lua.push_number(0.0);
        lua.push_text(c_api::arm_why().bytes().unwrap_or_default());
        return 2;
    }
    c_api::arm_refuse(CText::of(c"thread"));
    // The third argument: native_gate_pilot_scan_own_view (1 on; absent or 0 off), kept for the first pass's installs.
    super::scan_view::set_on(lua.number(3) > 0.5);
    let ticks = if delay > f64::from(TICK_MAX) { TICK_MAX + 1 } else { to_u32_c(delay) };
    let ok = c_api::accept_ui() != 0 && arm::arm(ticks, to_i32_c(suit));
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(c_api::arm_why().bytes().unwrap_or_default());
    2
}

/// gate.pilot_death_frame(): what changed since the last call ("die:1,create:1,live:1"), nil if nothing.
pub fn pilot_death_frame(lua: &mut Lua) -> i32 {
    let text = if c_api::accept_ui() != 0 { arm::take_events() } else { CText::NULL };
    match text.bytes() {
        Some(text) => lua.push_text(text),
        None => lua.push_nil(),
    }
    1
}

/// A runtime ID as a Lua number: 0 from 2^53 on (C's lua_pilot_death_id).
fn id_number(id: u64) -> f64 {
    if id < EXACT_IDS { id as f64 } else { 0.0 }
}

/// gate.pilot_death_cause(slot): tick, kill method, killer ID, the ship's ID, kills noted, the ship at the
/// last death or loss; (0): kills noted and deliveries off the UI thread; nil before any.
pub fn pilot_death_cause(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    if c_api::accept_ui() == 0
        || !slot.is_finite()
        || floor(slot) != slot
        || slot < 0.0
        || slot > f64::from(PLAYER_SLOTS)
    {
        lua.push_nil();
        return 1;
    }
    if slot == 0.0 {
        if c_api::armed() == 0 {
            lua.push_nil();
            return 1;
        }
        lua.push_number(c_api::causes_noted() as f64);
        lua.push_number(c_api::causes_elsewhere() as f64);
        return 2;
    }
    let Some(cause) = cause_note::of(to_u32_c(slot)) else {
        lua.push_nil();
        return 1;
    };
    lua.push_number(cause.tick as f64);
    lua.push_number(f64::from(cause.method));
    lua.push_number(id_number(cause.killer));
    lua.push_number(id_number(cause.ship));
    lua.push_number(f64::from(cause.count));
    lua.push_number(id_number(cause.dead_ship));
    6
}

/// A slot number (1..N) and a runtime ID as a decimal string (1..20 digits, no overflow), from an MD answer.
fn answer(lua: &Lua) -> Option<(u32, u64)> {
    let slot = lua.number(1);
    let text = lua.text(2);
    if c_api::accept_ui() == 0 {
        return None;
    }
    let whole = slot.is_finite() && slot >= 1.0 && slot <= f64::from(PLAYER_SLOTS) && floor(slot) == slot;
    let text = text.filter(|text| !text.is_empty() && text.len() <= 20 && whole)?;
    let mut runtime = 0u64;
    for &byte in text {
        let digit = u64::from(byte.wrapping_sub(b'0'));
        if digit > 9 || runtime > (u64::MAX - digit) / 10 {
            return None;
        }
        runtime = runtime * 10 + digit;
    }
    Some((to_u32_c(slot), runtime))
}

/// gate.pilot_death_ship(slot, runtime): the ship MD built for a slot waiting for one.
pub fn pilot_death_ship(lua: &mut Lua) -> i32 {
    let ok = answer(lua).is_some_and(|(slot, runtime)| arm::ship(slot, runtime));
    lua.push_flag(ok);
    1
}

/// Take the ship MD created for an added player in a continued game.
pub fn pilot_slot_made(lua: &mut Lua) -> i32 {
    let ok = answer(lua).is_some_and(|(slot, runtime)| c_api::slot_made(slot, runtime) != 0);
    lua.push_flag(ok);
    1
}

/// gate.pilot_death_suit(slot, runtime): the spacesuit MD built for a dead slot 2..N.
pub fn pilot_death_suit(lua: &mut Lua) -> i32 {
    let ok = answer(lua).is_some_and(|(slot, runtime)| arm::suit_ship(slot, runtime));
    lua.push_flag(ok);
    1
}

/// A slot 2..N of an armed death on the UI thread (C's `accept_ui() && pdeath_armed && <slot 2..N>`).
fn suited_slot(value: f64) -> Option<u32> {
    if c_api::accept_ui() == 0 || c_api::armed() == 0 {
        return None;
    }
    slot_of(value, 2.0)
}

/// gate.pilot_death_home(slot): the runtime ID of the ship a slot in its own spacesuit left, or nil.
pub fn pilot_death_home(lua: &mut Lua) -> i32 {
    let home = suited_slot(lua.number(1)).map_or(0, |slot| c_api::home(slot));
    if home != 0 && home < EXACT_IDS {
        lua.push_number(home as f64);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.pilot_death_leaves(slot): the runtime ID of the ship a walking slot 2..N goes into its suit from (the one it
/// stands in), or nil.
pub fn pilot_death_leaves(lua: &mut Lua) -> i32 {
    let ship = suited_slot(lua.number(1)).and_then(airlock::leaves).filter(|&id| id < EXACT_IDS);
    match ship {
        Some(id) => lua.push_number(id as f64),
        None => lua.push_nil(),
    }
    1
}

/// gate.pilot_death_range(slot, meters): the probe's distance from that suit to that ship (negative: none).
pub fn pilot_death_range(lua: &mut Lua) -> i32 {
    let (slot, meters) = (lua.number(1), lua.number(2));
    let ok = suited_slot(slot).is_some_and(|slot| c_api::range(slot, meters) != 0);
    lua.push_flag(ok);
    1
}

/// gate.pilot_death_out(slot): test only (the plan op slot_airlock): a walking slot 2..N leaves its ship as
/// its airlock action's apply makes it.
pub fn pilot_death_out(lua: &mut Lua) -> i32 {
    let ok = suited_slot(lua.number(1)).is_some_and(|slot| c_api::ask(slot, c_api::issued()) != 0);
    lua.push_flag(ok);
    1
}

/// Whole number tick in 1..=2^53-1 (exact Lua integer).
fn tick_of(value: f64) -> Option<u64> {
    let ok = value.is_finite() && floor(value) == value && value >= 1.0 && value < EXACT_IDS as f64;
    ok.then(|| to_u64_c(value))
}

/// Whole number kill method in 0..=255.
fn method_of(value: f64) -> Option<u32> {
    let ok = value.is_finite() && floor(value) == value && (0.0..=255.0).contains(&value);
    ok.then_some(to_u32_c(value))
}

/// gate.pilot_death_in_suit(slot): 1 while slot 1..N is alive in a spacesuit, else 0.
pub fn pilot_death_in_suit(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0
        && slot_of(lua.number(1), 1.0).is_some_and(super::dying::in_active_suit);
    lua.push_flag(ok);
    1
}

/// gate.pilot_slot_dead(slot): 1 from player 2..N's death to their respawn, else 0: the same on every PC in a step.
pub fn pilot_slot_dead(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0
        && slot_of(lua.number(1), 2.0).is_some_and(|slot| c_api::slot_dead(slot) != 0);
    lua.push_flag(ok);
    1
}

/// gate.pilot_death_suit_die(slot, due_tick, method): schedule a spacesuit death (oxygen / hull floor) for
/// slot 1..N at `due_tick` with kill method `method` (15 = suffocated; 0 = default). 1 accepted, 0 refused. With
/// dynamic sector loading and other players there the slot's own PC tells it, and every PC schedules it then.
pub fn pilot_death_suit_die(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0
        && slot_of(lua.number(1), 1.0).zip(tick_of(lua.number(2))).zip(method_of(lua.number(3))).is_some_and(
            |((slot, due), method)| {
                ship_lost::suit_ends(slot, due, method, c_api::issued())
                    .unwrap_or_else(|| arm::suit_die(slot, due, method, false))
            },
        );
    lua.push_flag(ok);
    1
}

/// gate.pilot_death_respawn(slot, due_tick): schedule a prompt /respawn for suited slot 1..N at `due_tick`.
/// 1 accepted, 0 refused.
pub fn pilot_death_respawn(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0
        && slot_of(lua.number(1), 1.0)
            .zip(tick_of(lua.number(2)))
            .is_some_and(|(slot, due)| arm::suit_die(slot, due, 0, true));
    lua.push_flag(ok);
    1
}

/// gate.pilot_suit_wares(slot): the suit macro of slot 2..N's own player and "ware:count,..." (what X4's
/// eject would build its spacesuit from), or nil and why.
pub fn pilot_suit_wares(lua: &mut Lua) -> i32 {
    // slot 1 too: the suit it asks for when X4 made no eject suit (respawn::stay_first) carries its own wares
    let any = (c_api::accept_ui() != 0 && c_api::armed() != 0).then(|| slot_of(lua.number(1), 1.0)).flatten();
    let Some(slot) = any else {
        lua.push_nil();
        lua.push_text(b"slot");
        return 2;
    };
    let mut why = CText::NULL;
    let mut suit_macro = [0u8; SUIT_ID];
    let mut text = [0u8; SUIT_TEXT_BYTES];
    let (mut length, mut wares) = (0usize, 0u32);
    let listed = c_api::suit_wares(
        slot,
        ptr::from_mut(&mut why),
        suit_macro.as_mut_ptr().cast(),
        text.as_mut_ptr().cast(),
        text.len(),
        ptr::from_mut(&mut length),
        ptr::from_mut(&mut wares),
    );
    if listed == 0 {
        lua.push_nil();
        lua.push_text(why.bytes().unwrap_or_default());
        return 2;
    }
    if wares != 0 && length == 0 {
        lua.push_nil();
        lua.push_text(b"text");
        return 2;
    }
    let macro_length = suit_macro.iter().position(|&b| b == 0).unwrap_or(SUIT_ID);
    lua.push_text(&suit_macro[..macro_length]);
    lua.push_text(&text[..length.min(text.len())]);
    2
}

/// gate.pilot_death_status(): the PILOT_DEATH row, or nil.
pub fn pilot_death_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_row(c"pilot_death_status", &mut out, |row| {
        if c_api::accept_ui() != 0 && c_api::armed() != 0 { status(row) } else { 0 }
    });
    1
}
