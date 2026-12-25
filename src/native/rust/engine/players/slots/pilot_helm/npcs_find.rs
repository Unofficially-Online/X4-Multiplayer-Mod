//! Lookups as X4's click and stand-up make them: the NPC in a slot's pilot seat, the aipilot at work, the click's
//! refusal. Called inside the callers' access-violation guards (a fault in X4's code lands there).
use core::ffi::c_int;

use x4::Address;

use super::c_api;
use x4::data;

/// The pilot position's connection type (what X4's control position lookup answers for it).
const PILOT_TYPE: c_int = data::control_position::proposed::CONNECTION_TYPE_PILOT as c_int;

/// Whether `component` is of class `class_id` by X4's IsClass on the live object: false for NULL or an unreadable
/// vtable (phelm_is).
pub fn is_class(component: Address, class_id: c_int) -> bool {
    match component.component() {
        None => false,
        Some(object) => object.is_class_live(class_id).unwrap_or(false),
    }
}

/// The NPC in the pilot seat of a ship: the ship's own seat, else the seat of the room the player sits in when that
/// is a room; an entity of class npc, else NULL (phelm_in_seat).
pub fn in_seat(ship: Address, room: Address) -> Address {
    let mut out = Address::NULL;
    c_api::occupant(ship, &mut out, PILOT_TYPE);
    if out.is_null()
        && !room.is_null()
        && room != ship
        && is_class(room, data::class_id::proposed::ROOM as c_int)
    {
        c_api::room_occupant(room, &mut out, PILOT_TYPE);
    }
    if !out.is_null() && is_class(out, data::class_id::proposed::NPC as c_int) { out } else { Address::NULL }
}

/// The aipilot post's entity of the ship when one is at work, else NULL (phelm_at_work).
pub fn at_work(ship: Address) -> Address {
    let mut out = Address::NULL;
    if c_api::at_work(ship) == 0 {
        return Address::NULL;
    }
    c_api::aipilot(ship, &mut out);
    out
}

/// X4's click refuses the seat: the ship's current order is critical and not the player's to cancel, or a
/// control entity sits at the other post (phelm_click_refused).
pub fn click_refused(ship: Address) -> bool {
    if order_critical_uncancellable(ship) {
        return true;
    }
    c_api::other_post(ship) != 0
}

/// The ship's current order is in state critical and its definition says the player may not cancel it; false
/// at the first unreadable or empty step (the read chain of phelm_click_refused, in C's order).
fn order_critical_uncancellable(ship: Address) -> bool {
    let orders = ship.offset(data::controllable::ORDERS);
    let Some(begin) = orders.read::<Address>() else { return false };
    let Some(end) = orders.offset(size_of::<Address>()).read::<Address>() else { return false };
    let Some(now) = ship.offset(data::controllable::CURRENT_ORDER_INDEX).read::<u64>() else { return false };
    if begin.is_null() || end < begin {
        return false;
    }
    let count = (end.value().wrapping_sub(begin.value()) as u64) / size_of::<Address>() as u64;
    if now >= count {
        return false;
    }
    let entry = (size_of::<Address>() as u64).wrapping_mul(now);
    let Some(order) = begin.offset(entry as usize).read::<Address>() else { return false };
    if order.is_null() {
        return false;
    }
    let Some(state) = order.offset(data::order::proposed::STATE).read::<i32>() else { return false };
    if state != data::order::proposed::STATE_CRITICAL as i32 {
        return false;
    }
    let Some(definition) = order.offset(data::order::proposed::DEFINITION).read::<Address>() else {
        return false;
    };
    if definition.is_null() {
        return false;
    }
    let Some(cancel) = definition.offset(data::order_definition::proposed::PLAYER_MAY_CANCEL).read::<u8>()
    else {
        return false;
    };
    cancel == 0
}
