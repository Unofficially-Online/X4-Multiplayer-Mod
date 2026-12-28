//! Slot one's suit, seat and walking transitions that leave the player alive.
use x4::c::flag;
use x4::data::{component, player_controller, space_suit};
use x4::guard::{Filter, catch};
use x4::{Address, CText, image};

use super::c_api::{self, PilotSlot};
use super::pins_verify::event;
use super::state::STATE;
use super::types::{DeathSlot, PLAYER_SLOTS};
use super::{dying, suit_launch, x4_needs};

/// A recent seat change permits vehicle adoption through the last tick of this window.
pub const WINDOW: u64 = 1800;

/// Record the latest permitted adoption tick.
pub fn allow(tick: u64) {
    c_api::allow_set(tick.wrapping_add(WINDOW));
}

/// An armed player without a current ship may always adopt a seat.
pub fn allowed(tick: u64, ship: *const u8) -> bool {
    c_api::armed() != 0 && (ship.is_null() || (c_api::allow_until() != 0 && tick <= c_api::allow_until()))
}

/// Read the class table before testing whether an image is present.
fn suited(ship: Address) -> bool {
    let Some(table) = ship.read::<Address>() else {
        return false;
    };
    let base = c_api::native_base();
    !base.is_null() && table == image::address_in(base, space_suit::global::SPACESUIT_VTABLE.rva)
}

/// X4 threw its player out of a ship shot down around them into a spacesuit: no action of theirs came
/// before it, and the ship need not be their own (315e78). A living suit X4's player controls is theirs
/// whatever they flew before. The event is the row that says it happened.
pub fn thrown(ship: Address) -> bool {
    let thrown = c_api::armed() != 0 && live(ship) && suited(ship);
    if thrown {
        event(CText::of(c"thrown"), 1);
    }
    thrown
}

/// Only a nonzero, readable runtime ID can identify a new ship.
fn identity(ship: Address) -> Option<u64> {
    if ship.is_null() {
        return None;
    }
    ship.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0)
}

/// The ship and identity X4's controller has already acquired.
fn controlled(controller: Address) -> Option<(Address, u64)> {
    if controller.is_null() {
        return None;
    }
    let ship = controller.offset(player_controller::proposed::CONTROLLED.offset).read()?;
    Some((ship, identity(ship)?))
}

/// Adopt an already controlled ship and start the diagnostic watch when it is a suit.
pub fn adopt(tick: u64, controller: Address) -> bool {
    let slot = c_api::pilot(1);
    let Some((ship, id)) = controlled(controller) else {
        c_api::vehicle_why(CText::of(c"vehicle_controller"));
        return false;
    };
    dying::end_fire(slot, 1);
    c_api::renew(slot, id);
    if c_api::resolve(slot) == 0 || c_api::pilot_object(slot) != ship {
        c_api::vehicle_why(CText::of(c"vehicle_unresolved"));
        return false;
    }
    c_api::native_pair(controller, ship);
    c_api::vehicle_live(c_api::death_record(1));
    c_api::vehicle_suit(flag(suited(ship)));
    c_api::allow_set(0);
    c_api::adopts_add();
    event(if c_api::in_suit() != 0 { CText::of(c"suit1") } else { CText::of(c"seat1") }, 1);
    if c_api::in_suit() != 0 {
        suit_launch::start(1, ship, tick);
    }
    true
}

/// Another player's slot (2..N) holds `ship` as its controlled or seated ship; not one they gave away
/// (pveh_other_slot_ship).
fn other_slot_ship(ship: Address) -> bool {
    let limit = c_api::slot_count().min(PLAYER_SLOTS);
    (2..=limit).any(|j| {
        let slot = c_api::pilot(j);
        ((c_api::pilot_resolved(slot) != 0 && c_api::pilot_object(slot) == ship)
            || (c_api::seated(j) != 0 && c_api::occupied_ship(j) == ship))
            && c_api::ship_given(j, ship) == 0
    })
}

/// Walk up to 16 parents of `ship`, returning true if any ancestor is a container (`U::Container`, class 0x6f).
fn ship_inside_walk(
    mut at: Address,
    mut parent_of: impl FnMut(Address) -> Option<Address>,
    mut is_container: impl FnMut(Address) -> Option<bool>,
) -> bool {
    for _ in 0..16 {
        let Some(parent) = (!at.is_null()).then(|| parent_of(at)).flatten().filter(|p| !p.is_null()) else {
            return false;
        };
        at = parent;
        match is_container(at) {
            Some(true) => return true,
            Some(false) => {}
            None => return false,
        }
    }
    false
}

/// A container ancestor (`U::Container`, class 0x6f) above `ship` means it is docked on a pad or stored inside a
/// station or carrier rather than flying free in a zone (pveh_ship_inside).
pub fn ship_inside(ship: Address) -> bool {
    ship_inside_walk(
        ship,
        |at| at.offset(component::PARENT.offset).read::<Address>(),
        |at| {
            let table = at.read::<Address>().filter(|p| !p.is_null())?;
            catch(Filter::AccessViolation, || x4_needs::is_container(at, table)).ok()
        },
    )
}

/// Slot 1 sat down in the pilot's seat of another docked ship (no PlayerController yet): adopt that ship
/// immediately so PFOOT_DOCKED tracks it, Get Up works, SAVE_SLOT saves it, and undocking later sees
/// `ship == pnat_ship_now` without relying on a bounded `pveh_allow_until` window (pveh_adopt_docked).
pub fn adopt_docked(ship: Address) -> bool {
    let slot = c_api::pilot(1);
    let death = c_api::death_record(1);
    if c_api::armed() == 0 || c_api::is_dead(slot) != 0 || c_api::in_suit() != 0 {
        return false;
    }
    let Some(id) = identity(ship) else {
        return false;
    };
    if !live(ship) || suited(ship) || other_slot_ship(ship) {
        return false;
    }
    let previous = c_api::vehicle_id(slot);
    c_api::vehicle_renew(slot, id);
    if c_api::resolve(slot) == 0 || c_api::pilot_object(slot) != ship {
        c_api::vehicle_revert(slot, previous);
        return false;
    }
    dying::end_fire(slot, 1);
    c_api::uncontrolled(ship);
    c_api::vehicle_live(death);
    c_api::vehicle_suit(0);
    c_api::allow_set(0);
    c_api::adopts_add();
    event(CText::of(c"seat1"), 1);
    true
}

/// Find the first ship starting at the component itself, stopping immediately on a class fault.
pub fn ship_from(mut at: Address) -> Option<Address> {
    for _ in 0..32 {
        if at.is_null() {
            return None;
        }
        let table = at.read::<Address>().filter(|p| !p.is_null())?;
        if catch(Filter::AccessViolation, || x4_needs::is_ship(at, table)).ok()? {
            return Some(at);
        }
        at = at.offset(component::PARENT.offset).read()?;
    }
    None
}

/// The test override also handles a null player. Otherwise start at the player's parent.
pub fn around(player: Address) -> Address {
    if c_api::around_test() != 0 {
        return c_api::around_ship(player);
    }
    if player.is_null() {
        return Address::NULL;
    }
    player.offset(component::PARENT.offset).read().and_then(ship_from).unwrap_or(Address::NULL)
}

/// The lookup falls back from the test player to slot one and then to pilot native.
fn player() -> Address {
    let test = STATE.vehicle_player_test.get();
    if !test.is_null() {
        return test;
    }
    let first = c_api::first_player();
    if first.is_null() { c_api::native_player() } else { first }
}

/// Only lifecycle zero denotes a live player or ship.
fn live(object: Address) -> bool {
    !object.is_null() && object.offset(component::LIFECYCLE).read::<u8>() == Some(0)
}

/// Resolve the ship around a walking player, rolling back only the runtime and seen fields on failure.
pub fn aboard(slot: *mut PilotSlot, death: *mut DeathSlot) -> bool {
    let player = player();
    if c_api::is_lost(death) == 0 || c_api::is_dead(slot) != 0 || c_api::in_suit() != 0 || !live(player) {
        return false;
    }
    let ship = around(player);
    let Some(id) = identity(ship) else {
        return false;
    };
    if !live(ship) || suited(ship) {
        return false;
    }
    let previous = c_api::vehicle_id(slot);
    c_api::vehicle_renew(slot, id);
    if c_api::resolve(slot) == 0 || c_api::pilot_object(slot) != ship {
        c_api::vehicle_revert(slot, previous);
        return false;
    }
    c_api::uncontrolled(ship);
    c_api::vehicle_live(death);
    c_api::aboards_add();
    c_api::aboard_set(0);
    event(CText::of(c"aboard1"), 1);
    true
}

/// Where X4's player is behind the teleport into its new ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// The controller holds the new ship.
    Seated,
    /// No controller, and the player stands inside the new ship.
    OnFoot,
    /// Neither.
    NotYet,
}

/// `held`: the ship the controller holds, if there is a controller; `around`: the living ship the player stands in.
fn arrival_of(new: u64, controller: bool, held: Option<u64>, around: Option<u64>) -> Arrival {
    if controller {
        if held == Some(new) { Arrival::Seated } else { Arrival::NotYet }
    } else if around == Some(new) {
        Arrival::OnFoot
    } else {
        Arrival::NotYet
    }
}

/// X4's player and the new ship `new` (its runtime ID, not 0), alike on every client: controller, parents and lives are
/// the simulation's. On foot only where the walking player is ours to follow.
pub fn arrival(new: u64, controller: Address) -> Arrival {
    let held = controlled(controller).map(|(_, id)| id);
    let player = player();
    let around = (controller.is_null() && c_api::foot_armed() != 0 && live(player))
        .then(|| around(player))
        .filter(|&ship| live(ship) && !suited(ship))
        .and_then(identity);
    arrival_of(new, !controller.is_null(), held, around)
}

/// A surviving player who left a suit walks on, possibly already aboard another ship.
pub fn left(slot: *mut PilotSlot, death: *mut DeathSlot, tick: u64, controller: *const u8) -> bool {
    if c_api::in_suit() == 0
        || c_api::is_dead(slot) != 0
        || c_api::is_lost(death) != 0
        || (!controller.is_null() && !dying::dying(slot))
        || !live(player())
    {
        return false;
    }
    c_api::vehicle_suit(0);
    c_api::lefts_add();
    dying::end_fire(slot, 1);
    c_api::vehicle_lost(death);
    c_api::uncontrolled(Address::NULL);
    if c_api::foot_armed() != 0 {
        c_api::walk_from(tick);
    }
    event(CText::of(c"left1"), 1);
    c_api::aboard_set(tick.wrapping_add(WINDOW));
    aboard(slot, death);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seated only in the new ship, on foot only inside it and without a controller; everything else waits.
    #[test]
    fn an_arrival_is_the_new_ship_held_or_walked_in() {
        assert_eq!(arrival_of(7, true, Some(7), None), Arrival::Seated);
        assert_eq!(arrival_of(7, true, Some(5), Some(7)), Arrival::NotYet);
        assert_eq!(arrival_of(7, true, None, Some(7)), Arrival::NotYet);
        assert_eq!(arrival_of(7, false, None, Some(7)), Arrival::OnFoot);
        assert_eq!(arrival_of(7, false, None, Some(5)), Arrival::NotYet);
        assert_eq!(arrival_of(7, false, None, None), Arrival::NotYet);
    }

    #[test]
    fn ship_inside_walk_detects_container_ancestor_and_bounds_depth() {
        let ship = Address::new(0x1000);
        let dockbay = Address::new(0x2000);
        let carrier = Address::new(0x3000);
        let zone = Address::new(0x4000);

        // Ship itself is a container, but only ancestors count: ship -> zone -> false.
        assert!(!ship_inside_walk(
            ship,
            |at| (at == ship).then_some(zone),
            |at| Some(at == ship || at == carrier),
        ));

        // Ship docked under dockbay -> carrier -> true.
        assert!(ship_inside_walk(
            ship,
            |at| match at {
                a if a == ship => Some(dockbay),
                a if a == dockbay => Some(carrier),
                _ => None,
            },
            |at| Some(at == carrier),
        ));

        // Null ship, unreadable parent, and faulted class test fail closed.
        assert!(!ship_inside_walk(Address::NULL, |_| Some(carrier), |_| Some(true)));
        assert!(!ship_inside_walk(ship, |_| None, |_| Some(true)));
        assert!(!ship_inside_walk(ship, |_| Some(dockbay), |_| None));

        // Depth cap (16) stops infinite parent loops.
        assert!(!ship_inside_walk(ship, |_| Some(dockbay), |_| Some(false)));
    }
}
