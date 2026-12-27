//! The Lua methods of the slots (C's pilot_slots/pilot_slots_lua.h; core/gate.c's method list, UI thread): a
//! diagnostic of the slots' players in X4's component registry, the seats' options, the posts that saves and
//! continued sessions name, a slot aboard another ship, and the stock callers' table.
use x4::Address;
use x4::Row;
use x4::float::{to_i32_c, to_u32_c};
use x4::lua::Lua;
use x4::math::floor;
use x4::registry;

use super::types::{PLAYER_SLOTS, POST_NAME_MAX};
use super::{c_api, lifecycle, scope_store, seat};

/// The registry's answer's buffer (`char out[PILOT_SLOTS * 40 + 8]`).
const REGISTRY_BYTES: usize = PLAYER_SLOTS as usize * 40 + 8;
/// The stock callers' text's buffer (`static char out[7168]`).
const CALLERS_BYTES: usize = 7168;

/// A slot 2..N given as a whole number (C's `isfinite(slot) && floor(slot) == slot && slot >= 2 && slot <=
/// PILOT_SLOTS`).
fn slot_of(value: f64) -> Option<u32> {
    let whole =
        value.is_finite() && floor(value) == value && value >= 2.0 && value <= f64::from(PLAYER_SLOTS);
    whole.then_some(to_u32_c(value))
}

/// The name of control post `post` (pslot_post_name), None when it has none.
fn post_name(post: i32) -> Option<([u8; POST_NAME_MAX + 1], usize)> {
    let mut name = [0u8; POST_NAME_MAX + 1];
    if !seat::post_name(post, Address::new(name.as_mut_ptr().addr()), name.len()) {
        return None;
    }
    let length = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    Some((name, length))
}

/// gate.pilot_slots_registry(): "k:id:found" per constructed slot player (found 1 = P_k, 2 = another object,
/// 0 = none), "-" none; nil off the UI thread or without the registry (every 600 ticks).
pub fn pilot_slots_registry(lua: &mut Lua) -> i32 {
    let map = if c_api::accept_ui() != 0 { registry::map() } else { None };
    let Some(map) = map else {
        lua.push_nil();
        return 1;
    };
    let mut out = [0u8; REGISTRY_BYTES];
    let mut at = 0usize;
    for k in 2..=PLAYER_SLOTS {
        if at >= REGISTRY_BYTES - 40 {
            break;
        }
        let made = c_api::slot_player(k);
        if made.is_null() {
            continue;
        }
        let Some(id) = made.offset(8).read::<u64>() else {
            continue;
        };
        let got = if id != 0 { registry::find_in(map, id, registry::FIND_MODE_COMPONENT) } else { None };
        let found = match got {
            Some(object) if object.address() == made => 1,
            Some(_) => 2,
            None => 0,
        };
        let mut row = Row::begin(&mut out[at..]);
        row.append_text(if at != 0 { "," } else { "" }).append_uint(k).append_text(":").append_hex_u64(id);
        row.append_text(":").append_int(found);
        at += row.len();
    }
    lua.push_text(if at != 0 { &out[..at] } else { b"-" });
    1
}

/// gate.pilot_first_stores(on) (native_gate_pilot_first_stores): an absent slot's first store at the take;
/// 1 for 0 or 1. Every client, before the take.
pub fn pilot_first_stores(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = on == 0.0 || on == 1.0;
    if ok {
        c_api::first_stores_set(to_i32_c(on));
    }
    lua.push_flag(ok);
    1
}

/// gate.pilot_slots_post(on) (native_gate_pilot_slots_post): in scope k ship k's post holds P_k (2: held);
/// a reloaded UI asking after the first tick gets the same answer.
pub fn pilot_slots_post(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok =
        (on == 0.0 || on == 1.0 || on == 2.0) && (c_api::issued() == 0 || c_api::post_on() == to_i32_c(on));
    if ok {
        c_api::post_on_set(to_i32_c(on));
    }
    lua.push_flag(ok);
    1
}

/// Set the seat repair switch before the first tick, or repeat the same setting on a UI reload.
pub fn pilot_seat_vector(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = (on == 0.0 || on == 1.0) && (c_api::issued() == 0 || c_api::vector_on() == to_i32_c(on));
    if ok {
        c_api::vector_on_set(to_i32_c(on));
    }
    lua.push_flag(ok);
    1
}

/// Only a matching request can be repeated once the first tick has run.
pub fn pilot_seat_settle(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = (on == 0.0 || on == 1.0) && (c_api::issued() == 0 || c_api::seat_settle() == to_i32_c(on));
    if ok {
        c_api::seat_settle_set(to_i32_c(on));
    }
    lua.push_flag(ok);
    1
}

/// gate.pilot_seat_live_pose(on) (native_gate_pilot_seat_live_pose): a late seat clears the slot ship's view
/// parents around its take, so every client reads the live pose. Armed before the HANDOVER it applies to.
pub fn pilot_seat_live_pose(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = c_api::accept_ui() != 0 && (on == 0.0 || on == 1.0);
    if ok {
        c_api::seat_live_pose_set(to_i32_c(on));
    }
    lua.push_flag(ok);
    1
}

/// gate.pilot_slot_post(slot): the name of the secondary control post slot 2..N sits at on its own ship, else
/// nil (the save's SAVE_SLOT row post=). Simulation state.
pub fn pilot_slot_post(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    if c_api::accept_ui() != 0
        && let Some(k) = slot_of(slot)
        && c_api::slot_seated(k) != 0
        && c_api::slot_at_post(k) != 0
        && c_api::slot_aboard(k).is_null()
        && let Some((name, length)) = post_name(c_api::slot_at_post(k))
    {
        lua.push_text(&name[..length]);
        return 1;
    }
    lua.push_nil();
    1
}

/// A post's name as a session may name it: a lowercase letter, then lowercase letters, digits and '_'.
fn post_name_ok(name: &[u8]) -> bool {
    name.first().is_some_and(u8::is_ascii_lowercase)
        && name.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// gate.pilot_slot_start_post(slot, name): a continued session's slot 2..N saved at that post takes its first
/// seat there (pslot_start_post); before its first seat; 1 kept.
pub fn pilot_slot_start_post(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    // C's strlen: the text up to its first 0.
    let name = lua.text(2).map(|text| &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())]);
    let mut ok = false;
    if c_api::accept_ui() != 0
        && let Some(k) = slot_of(slot)
        && let Some(name) = name
        && !name.is_empty()
        && name.len() <= POST_NAME_MAX
        && c_api::slot_seated(k) == 0
    {
        ok = post_name_ok(name);
        if ok {
            c_api::start_post_set(k, name.as_ptr(), name.len());
        }
    }
    lua.push_flag(ok);
    1
}

/// gate.pilot_slot_throttle(slot): how far slot 2..N's throttle is open, nil when it flies no ship (a save's
/// SAVE_SLOT_AFTER row throttle=). Simulation state.
pub fn pilot_slot_throttle(lua: &mut Lua) -> i32 {
    let slot = slot_of(lua.number(1)).filter(|_| c_api::accept_ui() != 0);
    match slot.and_then(scope_store::throttle).filter(|open| open.is_finite()) {
        Some(open) => lua.push_number(f64::from(open)),
        None => lua.push_nil(),
    }
    1
}

/// gate.pilot_slot_start_throttle(slot, open, travel): a continued session's slot 2..N had its throttle open so far
/// (pslot_start_throttle), and with travel 1 it flew in travel mode (pilot_start); before its first seat; 1 kept.
pub fn pilot_slot_start_throttle(lua: &mut Lua) -> i32 {
    let slot = slot_of(lua.number(1));
    let open = lua.number(2);
    let mut ok = false;
    if c_api::accept_ui() != 0
        && let Some(k) = slot
        && (-1.0..=1.0).contains(&open)
        && c_api::slot_seated(k) == 0
    {
        ok = true;
        c_api::start_throttle_set(k, open as f32);
        if lua.number(3) == 1.0 {
            c_api::start_travel_set(k);
        }
    }
    lua.push_flag(ok);
    1
}

/// gate.pilot_slot_aboard(slot): for a slot 2..N at a secondary post aboard another ship, the post's name and
/// the runtime ID of the room it is in, else nil (the save's SAVE_SLOT row aboard=). Simulation state.
pub fn pilot_slot_aboard(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    if c_api::accept_ui() != 0
        && let Some(k) = slot_of(slot)
        && c_api::slot_seated(k) != 0
        && c_api::slot_at_post(k) != 0
        && !c_api::slot_aboard(k).is_null()
        && !c_api::slot_walk_room(k).is_null()
        && let Some(room) = c_api::slot_walk_room(k).offset(8).read::<u64>()
        && room != 0
        && room < 1u64 << 53
        && let Some((name, length)) = post_name(c_api::slot_at_post(k))
    {
        lua.push_text(&name[..length]);
        lua.push_number(room as f64);
        return 2;
    }
    lua.push_nil();
    1
}

/// gate.pilot_stock_callers(): slot:caller rva:count of a slot controller's stock entries called outside its
/// scope while simulating (nil without slots 2..N).
pub fn pilot_stock_callers(lua: &mut Lua) -> i32 {
    let mut out = [0u8; CALLERS_BYTES];
    let n = if c_api::accept_ui() != 0 && c_api::armed() != 0 {
        x4::c::row(out.as_mut_ptr().cast(), out.len(), lifecycle::callers_text)
    } else {
        0
    };
    if n > 0 {
        lua.push_text(&out[..(n as usize).min(CALLERS_BYTES)]);
    } else {
        lua.push_nil();
    }
    1
}
