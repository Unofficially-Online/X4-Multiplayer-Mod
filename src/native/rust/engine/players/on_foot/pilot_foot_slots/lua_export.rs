//! The Lua surface: gate.pilot_foot_slots(), gate.pilot_chair(), gate.pilot_foot_seed(), gate.pilot_foot_settle()
//! (armed by the probe before the first tick) and the test readings gate.pilot_foot_floor(slot) and
//! gate.pilot_foot_walking(slot).
use x4::data::{component, connection, first_person_controller, std_string};
use x4::guard::{self, Filter};
use x4::lua::Lua;
use x4::{Address, CText};

use super::c_api;
use super::questions_resolve::walking_fpc;
use super::seats_find::fpc_of;
use super::slots_arm::{arm, chair_arm, seed_arm, settle_arm};
use super::state::slot;
use super::types::LAST_SLOT;
use super::{armed, read_object};

/// The longest floor name read (C's `char name[64]`).
const NAME_ROOM: usize = 64;

/// One arming method's answer: 1, or 0 and pstk_arm_why (pstk_arm_refuse("thread") first, as C).
fn answer(lua: &mut Lua, arm: fn() -> bool) -> i32 {
    c_api::arm_refuse(CText::of(c"thread"));
    let ok = c_api::accept_ui() != 0 && arm();
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(c_api::arm_why().bytes().expect("pstk_arm_why"));
    2
}

/// gate.pilot_foot_slots(): slots 2..N get up and walk on every client; 1, or 0 and the reason.
pub fn pilot_foot_slots(lua: &mut Lua) -> i32 {
    answer(lua, arm)
}

/// gate.pilot_chair(): the pilot chair of slots 2..N plays as X4's own player's; 1, or 0 and the reason.
pub fn pilot_chair(lua: &mut Lua) -> i32 {
    answer(lua, chair_arm)
}

/// gate.pilot_foot_seed(): a placing stand-up's base pose is the seat's UI anchor; 1, or 0 and the reason.
pub fn pilot_foot_seed(lua: &mut Lua) -> i32 {
    answer(lua, seed_arm)
}

/// gate.pilot_foot_settle(): the STOPGAP of a second stand-up; 1, or 0 and the reason.
pub fn pilot_foot_settle(lua: &mut Lua) -> i32 {
    answer(lua, settle_arm)
}

/// The Lua slot argument as a slot 1..N, or None (C: finite, whole, in range).
fn slot_argument(lua: &Lua) -> Option<u32> {
    let value = lua.number(1);
    let whole = value.is_finite() && x4::math::floor(value) == value;
    (c_api::accept_ui() != 0 && whole && value >= 1.0 && value <= f64::from(LAST_SLOT))
        .then(|| x4::float::to_u32_c(value))
}

/// The name of the connection the walker on `fpc` stands on, into `name`; its length, 0 none (bounded reads).
fn floor_name(fpc: Address, name: &mut [u8; NAME_ROOM]) -> usize {
    let Some(part) = read_object(fpc.offset(first_person_controller::FLOOR_PART)) else {
        return 0;
    };
    let Some(record) = read_object(part.offset(component::CONNECTION)) else {
        return 0;
    };
    let text_record = record.offset(connection::NAME);
    let Some(size) = text_record.offset(std_string::SIZE).read::<u64>() else {
        return 0;
    };
    let Some(capacity) = text_record.offset(std_string::CAPACITY).read::<u64>() else {
        return 0;
    };
    if size == 0 || size >= NAME_ROOM as u64 {
        return 0;
    }
    let mut text = text_record;
    if capacity > std_string::proposed::INLINE_CAPACITY_10 as u64 - 1 {
        match text_record.read::<Address>() {
            Some(pointer) => text = pointer,
            None => return 0,
        }
    }
    if text.is_null() || !text.read_into(&mut name[..size as usize]) {
        return 0;
    }
    size as usize
}

/// gate.pilot_foot_floor(slot): the connection name of the part that slot's walking player stands on, or nil (read
/// only, for the test ops).
pub fn pilot_foot_floor(lua: &mut Lua) -> i32 {
    let mut name = [0u8; NAME_ROOM];
    let mut length = 0;
    if let Some(k) = slot_argument(lua) {
        let mut fpc = Address::NULL;
        if k >= 2 {
            fpc = walking_fpc(k);
        } else {
            let p1 = c_api::p1_player();
            if !p1.is_null() && c_api::foot_armed() != 0 && c_api::foot_walking() != 0 {
                fpc = guard::catch(Filter::AccessViolation, || fpc_of(p1)).unwrap_or(Address::NULL);
            }
        }
        if !fpc.is_null() {
            length = floor_name(fpc, &mut name);
        }
    }
    if length != 0 {
        lua.push_text(&name[..length]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.pilot_foot_walking(slot): 1 while that slot's player is on foot, else 0 (simulation state: the same answer
/// on every client at the same tick).
pub fn pilot_foot_walking(lua: &mut Lua) -> i32 {
    let mut walking = false;
    if let Some(k) = slot_argument(lua) {
        walking = if k == 1 {
            c_api::foot_stands() != 0
        } else {
            armed() && c_api::slot_seated(k) != 0 && slot(k).walking.get() != 0
        };
    }
    lua.push_flag(walking);
    1
}
