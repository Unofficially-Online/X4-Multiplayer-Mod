//! Which ship a slot on foot stands in, and whether it may sit at its controls or a post there, as X4 decides for
//! its own player: its seat's ship, another ship of its own faction nobody else holds, or none.
use core::ffi::CStr;

use x4::Address;
use x4::data::{component, player};
use x4::guard::{self, Filter};

use super::state::STATE;
use super::types::{ANCESTOR_DEPTH, LAST_SLOT};
use super::{base, c_api, moves, questions_resolve, read_object, read_pointer};

/// The ship `c` is or is in, at most 32 up; null none or on a fault (pfslot_ship_of).
pub fn ship_of(mut c: Address) -> Address {
    for _ in 0..ANCESTOR_DEPTH {
        if c.is_null() {
            break;
        }
        let Some(vtable) = read_object(c) else {
            return Address::NULL;
        };
        let class = component::proposed::CLASS_SHIP as i32;
        let is = guard::catch(Filter::AccessViolation, || {
            c_api::class_test(vtable, component::slot::IS_CLASS.offset(), c, class)
        });
        match is {
            Err(_) => return Address::NULL,
            Ok(true) => return c,
            Ok(false) => {}
        }
        let Some(parent) = read_pointer(c.offset(component::PARENT.offset)) else {
            return Address::NULL;
        };
        c = parent;
    }
    Address::NULL
}

/// The other ship slot k stands in: null for its seat's ship, a ship its seat's ship is under, or none
/// (pfslot_ship_here).
pub fn ship_here(k: u32) -> Address {
    ship_at(k, false)
}

/// The ship around a slot, or null where that is its seat's ship.
fn other(here: Address, seat_ship: Address) -> Address {
    if here == seat_ship { Address::NULL } else { here }
}

/// The other ship slot k stands in, also one that carries its seat's ship: null in its seat's ship or none
/// (pfslot_ship_aboard).
pub fn ship_aboard(k: u32) -> Address {
    other(ship_of(c_api::slot_at(k)), c_api::slot_ship(k))
}

/// That ship when its seat's ship is docked or stored in it, else null (pfslot_carrier).
pub fn carrier(k: u32) -> Address {
    let here = ship_aboard(k);
    if !here.is_null() && c_api::under(c_api::slot_ship(k), here) != 0 { here } else { Address::NULL }
}

/// The local chair probe can include the assigned ship and its carrier. A sit-down that names no seat cannot: aboard
/// the carrier it leads home into the docked ship (pfslot_ship_at).
pub fn ship_at(k: u32, probe: bool) -> Address {
    if probe {
        return ship_of(c_api::slot_at(k));
    }
    if carrier(k).is_null() { ship_aboard(k) } else { Address::NULL }
}

/// Where player 1 is: what its Player is under; inside this client's presentation scope that pointer is the room
/// slot k stands in, so player 1's own, kept aside by the scope, is read there (pfslot_p1_place).
pub fn p1_place() -> Address {
    let p1 = c_api::p1_player();
    if p1.is_null() {
        return Address::NULL;
    }
    if c_api::present_open() != 0 {
        return c_api::present_parent_saved();
    }
    read_pointer(p1.offset(component::PARENT.offset)).unwrap_or(Address::NULL)
}

/// The ship's runtime ID, read guarded; None unreadable.
fn runtime_id(ship: Address) -> Option<u64> {
    ship.offset(component::RUNTIME_ID.offset).read::<u64>()
}

/// The ship is alive by its lifecycle byte (0), read guarded.
fn alive(ship: Address) -> bool {
    ship.offset(component::LIFECYCLE).read::<u8>() == Some(0)
}

/// The company slot k plays for (pfslot_company): its own ship's owner, else the one it last had (the ship was sold,
/// taken or is a wreck). In a game of one company that is X4's player faction even when none is remembered.
fn company(k: u32) -> Address {
    let kept = c_api::slot_faction(k);
    if !kept.is_null() && c_api::company_named(kept) != 0 {
        kept
    } else if c_api::own_companies() == 0 {
        c_api::player_faction_now()
    } else {
        Address::NULL
    }
}

/// The ship belongs to slot k's company: a test's answer as it gives it, else X4's owner (pfslot_same_company).
/// Never asked of the slot's own ship: one that is lost would shut every other ship to the slot.
fn same_company(k: u32, ship: Address) -> i32 {
    if STATE.owner_test.get().is_some() {
        return c_api::owner_test(ship, c_api::slot_ship(k));
    }
    let owner = c_api::trade_owner(ship);
    i32::from(!owner.is_null() && owner == company(k))
}

/// A zero control position cannot identify a pilot, even when both reads returned zero.
fn pilot_matches(position: i32, pilot: i32) -> bool {
    pilot != 0 && position == pilot
}

/// A seated pilot holds the controls until walking. Otherwise check the player's actual position and
/// which ship they are in, not one that carries it. Player 1's parent can be swapped by the presentation scope.
pub fn at_controls(j: u32, ship: Address) -> bool {
    let who = if j == 1 {
        c_api::p1_player()
    } else if moves(j) {
        c_api::slot_player(j)
    } else {
        return false;
    };
    let mut pilot = STATE.pilot_position_test.get();
    if ship.is_null() {
        return false;
    }
    if moves(j)
        && c_api::slot_seated(j) != 0
        && c_api::slot_ship(j) == ship
        && questions_resolve::walking_fpc(j).is_null()
    {
        return true;
    }
    if who.is_null() {
        return false;
    }
    let Some(position) = who.offset(player::CONTROL_POSITION).read::<i32>() else {
        return false;
    };
    if pilot == 0 {
        if base().is_null() {
            return false;
        }
        pilot = c_api::pilot_position_at().read::<i32>().unwrap_or(0);
    }
    if !pilot_matches(position, pilot) {
        return false;
    }
    if j == 1 {
        return ship_of(p1_place()) == ship;
    }
    c_api::slot_ship(j) == ship
        || read_pointer(who.offset(component::PARENT.offset)).is_some_and(|at| ship_of(at) == ship)
}

/// Why slot k may not sit down at that ship's controls: None it may, else the term the click's row names
/// (pfslot_sit_term).
pub fn sit_term(k: u32, ship: Address) -> Option<&'static CStr> {
    let id = if ship.is_null() { None } else { runtime_id(ship) };
    if id.unwrap_or(0) == 0 {
        return Some(c"no_ship");
    }
    if !alive(ship) {
        return Some(c"dying");
    }
    let entry = read_object(ship).and_then(|vtable| read_pointer(c_api::take_entry(vtable)));
    if entry != Some(c_api::take_function()) {
        return Some(c"take");
    }
    if same_company(k, ship) == 0 {
        return Some(c"owner");
    }
    if at_controls(1, ship) {
        return Some(c"p1_controls");
    }
    let mut j = 2;
    while j <= c_api::slot_count() && j <= LAST_SLOT {
        if j != k && at_controls(j, ship) {
            return Some(c"slot_seat");
        }
        j += 1;
    }
    None
}

/// Slot k may sit at that ship's controls (pfslot_may_sit).
pub fn may_sit(k: u32, ship: Address) -> bool {
    sit_term(k, ship).is_none()
}

/// Slot k may sit at a secondary post of that ship: another live ship of its own faction (in coop, another player's);
/// a test's answer as it gives it (pfslot_may_post).
pub fn may_post(k: u32, ship: Address) -> i32 {
    let seat_ship = c_api::slot_ship(k);
    if ship.is_null() || seat_ship.is_null() || ship == seat_ship {
        return 0;
    }
    match runtime_id(ship) {
        Some(id) if id != 0 => {}
        _ => return 0,
    }
    if !alive(ship) {
        return 0;
    }
    same_company(k, ship)
}

#[cfg(test)]
/// Boundary cases for this module.
mod tests {
    use super::pilot_matches;

    /// A missing or different pilot position leaves the chair available.
    #[test]
    fn only_the_pilot_position_holds_the_chair() {
        assert!(!pilot_matches(0, 0));
        assert!(!pilot_matches(0, 119));
        assert!(!pilot_matches(120, 119));
        assert!(pilot_matches(119, 119));
    }
}

#[cfg(test)]
/// The ship around a slot against its seat's ship.
mod chair_tests {
    use super::*;

    /// The assigned ship is never another ship, any other one is, and none stays none.
    #[test]
    fn the_assigned_ship_is_not_another_ship() {
        let (ship, big) = (Address::new(16), Address::new(32));
        assert!(other(ship, ship).is_null());
        assert!(other(big, ship) == big && other(big, Address::NULL) == big);
        assert!(other(Address::NULL, ship).is_null() && other(Address::NULL, Address::NULL).is_null());
    }
}
