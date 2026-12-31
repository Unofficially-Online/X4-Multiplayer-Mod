//! A docked ship's seat: a slot whose ship is docked sits in it without a PlayerController, as X4's own player does.
//! Docked by X4's own answer, a docking or undocking controller, or a container above (stored in a carrier).
use x4::Address;
use x4::data::{class_id, component};
use x4::guard::{self, Filter};

use super::c_api;
use super::read_object;
use super::state::{STATE, bump};
use super::types::DOCK_DEPTH;

/// One step up from `c`: its parent and the parent's vtable, both read guarded and non-null; None ends the walk
/// (C's `read_local(c + 0x70, &c, 8) && c && read_local(c, &vt, 8) && vt`).
fn parent_and_vtable(c: Address) -> Option<(Address, Address)> {
    let parent = read_object(c.offset(component::PARENT.offset))?;
    let vtable = read_object(parent)?;
    Some((parent, vtable))
}

/// X4's IsClass of `c` by `vtable`, guarded as C guards the call (the entry's load inside); None on a fault.
fn class_guarded(vtable: Address, c: Address, class: i32) -> Option<bool> {
    guard::catch(Filter::AccessViolation, || {
        c_api::class_test(vtable, component::slot::IS_CLASS.offset(), c, class)
    })
    .ok()
}

/// A container above the ship (stored in a carrier, or at a dock), at most 16 up (pfslot_ship_inside).
pub fn ship_inside(ship: Address) -> bool {
    let mut c = ship;
    for _ in 0..DOCK_DEPTH {
        let Some((parent, vtable)) = parent_and_vtable(c) else {
            return false;
        };
        c = parent;
        match class_guarded(vtable, c, class_id::proposed::CONTAINER as i32) {
            None => return false,
            Some(true) => return true,
            Some(false) => {}
        }
    }
    false
}

/// X4's dock connection counts only while a docking bay is above the ship (X4 can leave the connection on a ship that
/// has flown on, and saves it); a left-over one is counted (pfslot_dock_held).
fn dock_held(ship: Address) -> bool {
    let dock = match STATE.dock_test.get() {
        Some(_) => c_api::dock_test(ship),
        None => {
            let mut dock = Address::NULL;
            if guard::catch(Filter::AccessViolation, || c_api::docked_answer(ship, &mut dock)).is_err() {
                return false;
            }
            dock
        }
    };
    if dock.is_null() {
        return false;
    }
    let mut c = ship;
    for _ in 0..DOCK_DEPTH {
        let Some((parent, vtable)) = parent_and_vtable(c) else {
            break;
        };
        c = parent;
        // unreadable: X4's own answer
        if class_guarded(vtable, c, component::proposed::CLASS_DOCKING_BAY as i32) != Some(false) {
            return true;
        }
    }
    bump(&STATE.dock_leftovers);
    false
}

/// A docking bay above an undocking ship, at most 16 up; a fault answers docked (pfslot_ship_docked's walk).
fn bay_above(ship: Address) -> bool {
    let mut c = ship;
    for _ in 0..DOCK_DEPTH {
        let Some((parent, vtable)) = parent_and_vtable(c) else {
            return false;
        };
        c = parent;
        if class_guarded(vtable, c, component::proposed::CLASS_DOCKING_BAY as i32) != Some(false) {
            return true;
        }
    }
    false
}

/// X4's docking controller holds the ship: a docking bay or a container is above it (pfslot_docks_held). X4 hangs a ship on
/// its bay first and gives it that controller then (0x540530). On a ship out in its zone the controller is left over: X4 let
/// the ship go at once (0x5423c0), which replaces the controller of its own player's ship alone. MEASURED (s1-0550h-13-walk):
/// player 2 docked beside player 1 and took off alone; on player 1's PC his ship had no player's controls from there on.
fn docks_held(ship: Address) -> bool {
    let is_held = bay_above(ship) || ship_inside(ship);
    if !is_held {
        bump(&STATE.dock_leftovers);
    }
    is_held
}

/// The walking seat's question: is the ship docked or stored (pfslot_ship_docked). A test's answer as it gives it.
pub fn ship_docked(ship: Address) -> i32 {
    if STATE.ship_docked_test.get().is_some() {
        return c_api::ship_docked_test(ship);
    }
    if ship.is_null() || super::base().is_null() {
        return 0;
    }
    // Its undocking controller says nothing by itself; its docking controller: docked or on the way in, unless left over.
    if c_api::foot_ship_undocks(ship) != 0 {
        return i32::from(bay_above(ship));
    }
    if c_api::foot_ship_docks(ship) != 0 {
        return i32::from(docks_held(ship));
    }
    if ship_inside(ship) {
        bump(&STATE.dock_inside);
        return 1;
    }
    if c_api::poll_on() == 0 {
        return 1; // X4's answer cannot be asked on this image: a docked seat stays docked
    }
    i32::from(dock_held(ship))
}

/// A seat's question (pilot_slots' pslot_seat): docked or stored by X4's own answers only; where X4 cannot be asked,
/// not docked (pfslot_seat_docked). A test's answer as it gives it.
pub fn seat_docked(ship: Address) -> i32 {
    if STATE.ship_docked_test.get().is_some() {
        return c_api::ship_docked_test(ship);
    }
    if ship.is_null() || super::base().is_null() {
        return 0;
    }
    if c_api::foot_ship_undocks(ship) != 0 || c_api::foot_ship_docks(ship) != 0 {
        return ship_docked(ship);
    }
    if ship_inside(ship) {
        return 1;
    }
    if STATE.dock_test.get().is_none() && c_api::poll_on() == 0 && c_api::docked_pin_ok() == 0 {
        return 0;
    }
    i32::from(dock_held(ship))
}
