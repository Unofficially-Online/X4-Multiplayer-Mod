//! The seat's change into another ship of the slot's faction, in the pass outside every scope: the walk ends, the
//! seat is released and the slot seated in that ship as a respawn seats it.
use x4::Address;
use x4::data::{class_id, component, first_person_controller, player};

use super::c_api;
use super::docks_resolve::ship_docked;
use super::fail_with;
use super::ships_resolve::{may_sit, ship_aboard};
use super::state::{STATE, bump, slot};
use super::types::BANK_BYTES;

/// Slot k's due sit-down in another ship, if any: true done or nothing due, false failed (pfslot_reseat).
pub fn reseat(k: u32) -> bool {
    let walk = slot(k);
    let ship = walk.reseat.get();
    if ship.is_null() {
        return true;
    }
    walk.reseat.set(Address::NULL);
    let still_due = c_api::death_armed() != 0
        && c_api::slot_seated(k) != 0
        && walk.walking.get() != 0
        && c_api::pilot_dead(k) == 0
        && ship.offset(component::RUNTIME_ID.offset).read::<u64>() == Some(walk.reseat_id.get())
        && may_sit(k, ship)
        && (ship == c_api::slot_ship(k) || ship_aboard(k) == ship);
    if !still_due {
        bump(&STATE.foreign);
        return true;
    }
    let id = walk.reseat_id.get();
    let here = c_api::slot_at(k);
    let left_object = c_api::body_up_id(here, class_id::proposed::OBJECT as i32);
    let left_room = c_api::body_up_id(here, class_id::proposed::ROOM as i32);
    let fpc = walk.fpc.get();
    if !fpc.is_null() {
        fpc.offset(first_person_controller::SEATED).store_plain::<u8>(1); // the walk ends as a sit-down ends it
    }
    c_api::slot_player(k).offset(player::proposed::FIRST_PERSON_CONTROLS).store_plain::<u8>(0);
    walk.bank.set([0; BANK_BYTES]);
    walk.walking.set(0);
    if c_api::body_release(k) == 0 {
        return fail_with(c"slot_reseat_body");
    }
    if c_api::slot_release(k) == 0 {
        return fail_with(c"slot_reseat_release");
    }
    let docked = ship_docked(ship);
    c_api::set_seat_untaken(docked);
    let seated = c_api::seat_as(k, id, docked);
    c_api::set_seat_untaken(0);
    if seated == 0 {
        return fail_with(c"slot_reseat_seat");
    }
    c_api::vehicle_changed(k, left_object, left_room); // MD: its player in that ship's cockpit now
    c_api::vehicle_control(k, 1); // ...at its controls, docked or not, as X4 says it
    bump(&walk.sat);
    bump(&STATE.reseats);
    true
}
