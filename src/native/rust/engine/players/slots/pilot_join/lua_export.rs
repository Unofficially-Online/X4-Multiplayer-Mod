//! The Lua methods: the join core's calls at the join save and on the joiner, the window's flag and experiments,
//! the status row, and gate.pilot_dump (a diagnostic of a slot's X4 objects; reads only).
use x4::float::{floor, to_u32_c, to_u64_c};
use x4::lua::Lua;
use x4::{Address, Row, data};

use super::state::STATE;
use super::types::{DUMP_BYTES, DUMP_OFFSET_MAX, SLOTS, SNAP_BYTES, STATUS_TEXT_BYTES};
use super::{c_api, park_arm, players_encode, tables_encode};

/// gate.pilot_join_park_at(T): from the join core's save_at, on every client; 1 armed.
pub fn pilot_join_park_at(lua: &mut Lua) -> i32 {
    let tick = lua.number(1);
    let armed = c_api::accept_ui() != 0
        && c_api::stats_active() != 0
        && tick.is_finite()
        && floor(tick) == tick
        && tick > 0.0
        && park_arm::arm(to_u64_c(tick)) != 0;
    lua.push_flag(armed);
    1
}

/// gate.pilot_players_state(): the join provider 'pilot_players' (nil when it does not fit).
pub fn pilot_players_state(lua: &mut Lua) -> i32 {
    let out = STATE.players_out.bytes_mut();
    let n = if c_api::accept_ui() != 0 && c_api::pilot_armed() != 0 { players_encode::state(out) } else { 0 };
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.pilot_join_state(): the pilot tables a joiner needs at T+1 ('pilot_state'), nil when too large.
pub fn pilot_join_state(lua: &mut Lua) -> i32 {
    let out = STATE.tables_out.bytes_mut();
    let n = if c_api::accept_ui() != 0 && c_api::pilot_armed() != 0 {
        tables_encode::tables_state(out, c_api::issued())
    } else {
        0
    };
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.pilot_join_in_window(1): the joiner's resume inside the window (diagnostic, before the first tick).
pub fn pilot_join_in_window(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    if c_api::accept_ui() != 0 && on == 1.0 && c_api::issued() == 0 {
        c_api::set_in_window_diag(1);
    }
    lua.push_number(f64::from(c_api::in_window_diag()));
    1
}

/// gate.pilot_join_slotk_quats(1): a joiner's slot k also takes the session's three controller quaternions
/// (experiment, before the first tick).
pub fn pilot_join_slotk_quats(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    if c_api::accept_ui() != 0 && on == 1.0 && c_api::issued() == 0 {
        c_api::set_slotk_quats(1);
    }
    lua.push_number(f64::from(c_api::slotk_quats()));
    1
}

/// gate.pilot_join_slotk_words(mask): the slot-1-only word groups a joiner's slot k takes as well (1..63;
/// experiment, before the first tick; later the mask it has only); the mask, 0 refused.
pub fn pilot_join_slotk_words(lua: &mut Lua) -> i32 {
    let m = lua.number(1);
    if c_api::accept_ui() == 0
        || !(1.0..=63.0).contains(&m)
        || f64::from(to_u32_c(m)) != m
        || (c_api::issued() != 0 && c_api::slotk_mask() != to_u32_c(m))
    {
        lua.push_number(0.0);
        return 1;
    }
    c_api::set_slotk_mask(to_u32_c(m));
    lua.push_number(m);
    1
}

/// gate.pilot_dump(slot, which, offset): 256 bytes from offset, as hex, of slot k's ship (0), its controller (1),
/// agent (2), solver (3), player (4) or the resume's snapshots of its controller (5, 6); nil when unreadable.
pub fn pilot_dump(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let which = lua.number(2);
    let offset = lua.number(3);
    let mut bytes = [0u8; DUMP_BYTES];
    if c_api::accept_ui() == 0
        || !(slot >= 1.0 && slot <= SLOTS as f64)
        || floor(slot) != slot
        || !(0.0..=6.0).contains(&which)
        || floor(which) != which
        || !(0.0..=DUMP_OFFSET_MAX).contains(&offset)
        || floor(offset) != offset
    {
        lua.push_nil();
        return 1;
    }
    let mut from_snapshot = false;
    if which >= 5.0 {
        // the resume's snapshots of the slot's controller (pjoin_snap)
        let w = to_u32_c(which) - 5;
        let k = to_u32_c(slot);
        if STATE.snap_ok.at2(w as usize, k as usize) == 0 || offset + DUMP_BYTES as f64 > SNAP_BYTES as f64 {
            lua.push_nil();
            return 1;
        }
        let at = to_u32_c(offset) as usize;
        bytes.copy_from_slice(&STATE.snap[w as usize][k as usize].bytes_mut()[at..at + DUMP_BYTES]);
        from_snapshot = true;
    }
    let index = to_u32_c(slot) - 1;
    let base = if from_snapshot {
        Address::NULL
    } else if which == 0.0 {
        c_api::pilot_slot_object(index)
    } else if which == 2.0 {
        c_api::pilot_slot_agent(index)
    } else if which == 3.0 {
        c_api::pilot_slot_solver(index)
    } else if which == 4.0 {
        if slot == 1.0 { c_api::slot_p1() } else { c_api::slot_player(to_u32_c(slot)) }
    } else {
        let object = c_api::pilot_slot_object(index);
        if object.is_null() {
            Address::NULL
        } else {
            match object.offset(data::positional::MOVEMENT_CONTROLLER).read::<usize>() {
                Some(controller) => Address::new(controller),
                None => Address::NULL,
            }
        }
    };
    if !from_snapshot && (base.is_null() || !base.offset(to_u32_c(offset) as usize).read_into(&mut bytes)) {
        lua.push_nil();
        return 1;
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut hex = [0u8; 2 * DUMP_BYTES];
    for (i, &byte) in bytes.iter().enumerate() {
        hex[2 * i] = DIGITS[usize::from(byte >> 4)];
        hex[2 * i + 1] = DIGITS[usize::from(byte & 15)];
    }
    lua.push_text(&hex);
    1
}

/// gate.pilot_join_status(): the probe's join row, or nil.
pub fn pilot_join_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_TEXT_BYTES];
    let n = if c_api::accept_ui() != 0 {
        let mut row = Row::begin(&mut out);
        super::status_write::status(&mut row);
        row.length()
    } else {
        0
    };
    if n > 0 && (n as usize) < STATUS_TEXT_BYTES {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}
