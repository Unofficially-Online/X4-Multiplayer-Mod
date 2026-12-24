//! Looking up a seat: a component's class through its vtable, a class above it, a player's first-person controller,
//! and the seat's connection and record for a player's control position (callers catch faults).
use x4::Address;
use x4::data::{
    class_id, component, control_position, first_person_controller, movement_controller, player, positional,
};

use super::c_api;
use super::read_pointer;
use super::types::{ANCESTOR_DEPTH, CHAIN_STEPS};

/// X4's class test of `component` through its vtable entry at byte `slot_offset`: plain loads of the vtable and
/// the entry, as C reads them (callers catch faults; pfslot_is).
pub fn is_of(component: Address, class: i32, slot_offset: usize) -> bool {
    let vtable = component.load_plain::<Address>();
    c_api::class_test(vtable, slot_offset, component, class)
}

/// The first component at or above `start` of class `class` (IsClass slot), at most 32 up; None without one
/// or when a parent is unreadable (pfslot_ancestor_from).
pub fn ancestor_from(mut c: Address, class: i32) -> Option<Address> {
    for _ in 0..ANCESTOR_DEPTH {
        if c.is_null() {
            break;
        }
        if is_of(c, class, component::slot::IS_CLASS.offset()) {
            return Some(c);
        }
        c = read_pointer(c.offset(component::PARENT.offset))?;
    }
    None
}

/// The first component above `component` of class `class` (IsClass slot), at most 32 up; None without one or when a
/// parent is unreadable (pfslot_ancestor).
pub fn ancestor(component: Address, class: i32) -> Option<Address> {
    if component.is_null() {
        return None;
    }
    let c = read_pointer(component.offset(component::PARENT.offset))?;
    ancestor_from(c, class)
}

/// The FirstPersonController in a player's movement controller chain, as X4 finds it for its own player: each
/// controller's class test, then the next (pfslot_fpc_of). Null none.
pub fn fpc_of(player_object: Address) -> Address {
    if player_object.is_null() {
        return Address::NULL;
    }
    let Some(mut c) = read_pointer(player_object.offset(positional::MOVEMENT_CONTROLLER)) else {
        return Address::NULL;
    };
    let fpc_class = first_person_controller::proposed::CLASS_FIRST_PERSON_CONTROLLER as i32;
    for _ in 0..CHAIN_STEPS {
        if c.is_null() {
            break;
        }
        let vtable = c.load_plain::<Address>();
        if c_api::class_test(vtable, movement_controller::slot::IS_CLASS.offset(), c, fpc_class) {
            return c;
        }
        c = c_api::controller_next(vtable, c);
    }
    Address::NULL
}

/// The seat's record for canonical `(parent, position)` and `out` = {target, connection} (both null: none),
/// on the ship at or above `parent`, else the room at or above `parent` or the ship's cockpit room
/// (pfslot_seat_lookup_at; callers guard). Writes `ship_out` when provided.
pub fn seat_lookup_at(
    parent: Address,
    position: i32,
    out: &mut [Address; 2],
    ship_out: Option<&mut Address>,
) -> Address {
    let ship = ancestor_from(parent, component::proposed::CLASS_SHIP as i32);
    let mut dock = ancestor_from(parent, class_id::proposed::ROOM as i32);
    if let Some(slot) = ship_out {
        *slot = ship.unwrap_or(Address::NULL);
    }
    if dock.is_none()
        && let Some(ship) = ship
        && let Some(room) = read_pointer(c_api::ship_room(ship))
        && !room.is_null()
        && is_of(room, c_api::room_class(), component::slot::IS_CLASS.offset())
    {
        dock = Some(room);
    }
    let none = control_position::proposed::CONNECTION_TYPE_NONE as i32;
    let mut kind = none;
    if ship.is_some() && dock.is_some() {
        kind = c_api::connection_type(position);
    }
    let mut record = Address::NULL;
    *out = [Address::NULL; 2];
    if kind != none {
        let ship = ship.unwrap_or(Address::NULL);
        let dock = dock.unwrap_or(Address::NULL);
        if c_api::ship_connection(ship, out, kind) != 0 {
            record = c_api::ship_record(ship, kind);
        } else {
            *out = [Address::NULL; 2];
            if c_api::dock_connection(dock, out, kind) != 0 {
                record = c_api::dock_record(dock, kind);
            } else {
                *out = [Address::NULL; 2];
            }
        }
    }
    record
}

/// The seat's record for the player's control position and `out` = {target, connection} (both null: none), on the
/// ship, else the room above it or the ship's cockpit room, as X4 finds them (pfslot_seat_lookup; callers guard).
pub fn seat_lookup(player_object: Address, out: &mut [Address; 2]) -> Address {
    if player_object.is_null() {
        *out = [Address::NULL; 2];
        return Address::NULL;
    }
    let Some(parent) = read_pointer(player_object.offset(component::PARENT.offset)) else {
        *out = [Address::NULL; 2];
        return Address::NULL;
    };
    let position = player_object.offset(player::CONTROL_POSITION).load_plain::<i32>();
    seat_lookup_at(parent, position, out, None)
}
