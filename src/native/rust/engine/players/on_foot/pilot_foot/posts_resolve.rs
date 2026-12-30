//! Where slot 1 is: off its seat, at a control position of a ship (the pilot's seat or a secondary post), in a
//! ship whose movement controller is X4's docking or undocking one. Simulation state only.
use x4::Address;
use x4::data::{component, dock_movement_controller, player, positional, undock_movement_controller};

use super::state::STATE;
use super::types::{FootState, LAST_SLOT, POST_DEPTH};
use super::{at, base, c_api, read_pointer};

/// Slot 1 off its seat: X4 skips its PlayerController's update, and slots 2..N update the frame after
/// (pfoot_walking).
pub fn walking() -> bool {
    STATE.armed.is_set() && STATE.state.get() != FootState::SEATED
}

/// Player 1 as a save has them: on foot too where a script put them, though X4 still counts them as in the seat. A load
/// that takes them for the pilot of the ship around them would give them that ship (pfoot_stands).
pub fn stands() -> bool {
    let state = STATE.state.get();
    STATE.armed.is_set()
        && (state == FootState::WALKING || (state == FootState::DOCKED && STATE.script_seat.is_set()))
}

/// Slot 1 seated somewhere it does not fly from: docked in its seat, or at a secondary post
/// (pfoot_seated_off_controls).
pub fn seated_off_controls() -> bool {
    let state = STATE.state.get();
    state == FootState::DOCKED || state == FootState::POST
}

/// Slot 1 counts as walking, but sits: a chair that is no post of a ship a player flies (the captain's quarters
/// of a parked ship, a station's room). Read from X4's player, the same on every client (pfoot_in_chair).
pub fn in_chair() -> bool {
    STATE.state.get() == FootState::WALKING && c_api::canon_seated() != 0
}

/// Slot 1 in a seat of any kind: it can get up (pfoot_sits).
pub fn sits() -> bool {
    STATE.state.get() == FootState::SEATED || seated_off_controls() || in_chair()
}

/// X4's player at a control position of `ship`, a parent within POST_DEPTH: `want_pilot` the pilot's seat, else a
/// secondary post (pfoot_aboard_at).
pub fn aboard_at(player_object: Address, ship: Address, want_pilot: bool) -> bool {
    if player_object.is_null() || ship.is_null() || base().is_null() {
        return false;
    }
    let Some(position) = player_object.offset(player::CONTROL_POSITION).read::<i32>() else { return false };
    let Some(pilot) = at(player::global::CONTROL_POSITION_PILOT.rva).read::<i32>() else { return false };
    let Some(none) = at(player::global::CONTROL_POSITION_NONE.rva).read::<i32>() else { return false };
    if position == 0 || position == none || (position == pilot) != want_pilot {
        return false;
    }
    let Some(mut p) = read_pointer(player_object.offset(component::PARENT.offset)) else { return false };
    let mut depth = 0;
    while !p.is_null() && depth < POST_DEPTH {
        if p == ship {
            return true;
        }
        match read_pointer(p.offset(component::PARENT.offset)) {
            Some(up) if up != p => p = up,
            _ => break,
        }
        depth += 1;
    }
    false
}

/// Pure control-position predicate for the pilot's seat (neither 0 nor `none`, and equal to `pilot`).
fn pilot_seat_position(position: i32, pilot: i32, none: i32) -> bool {
    position != 0 && position != none && position == pilot
}

/// X4's player read and at the pilot's control position (neither 0 nor none) (pfoot_in_pilot_seat).
pub fn in_pilot_seat(player_object: Address) -> bool {
    if player_object.is_null() || base().is_null() {
        return false;
    }
    let Some(position) = player_object.offset(player::CONTROL_POSITION).read::<i32>() else { return false };
    let Some(pilot) = at(player::global::CONTROL_POSITION_PILOT.rva).read::<i32>() else { return false };
    let Some(none) = at(player::global::CONTROL_POSITION_NONE.rva).read::<i32>() else { return false };
    pilot_seat_position(position, pilot, none)
}

/// X4's player read and NOT at the pilot's control position (none, or a post): out of the seat;
/// false unread: a docked pilot stays docked (pfoot_left_pilot_seat).
pub fn left_pilot_seat(player_object: Address) -> bool {
    if player_object.is_null() || base().is_null() {
        return false;
    }
    let Some(position) = player_object.offset(player::CONTROL_POSITION).read::<i32>() else { return false };
    let Some(pilot) = at(player::global::CONTROL_POSITION_PILOT.rva).read::<i32>() else { return false };
    position != pilot
}

/// X4's player off the pilot's seat, but still inside `ship`: X4 stood it up without a GET_UP (pfoot_put_out).
/// X4 does so with its own player when their ship changes hands: the sale of the ship they sit in. Simulation
/// state, the same on every client.
pub fn put_out(player_object: Address, ship: Address) -> bool {
    !ship.is_null() && left_pilot_seat(player_object) && c_api::ship_around(player_object) == ship
}

/// X4's player in something else than `ship`, though nobody stood it up: an X4 script put it there (pfoot_moved_out;
/// add_actor_to_room 0xbe9550, for a player a bare connect 0x55b840). Only the stand-up 0x716e20 clears the control
/// position, so a player moved out of the pilot's seat still counts as in it. Simulation state, the same on every
/// client.
pub fn moved_out(player_object: Address, ship: Address) -> bool {
    if ship.is_null() || player_object.is_null() || base().is_null() {
        return false;
    }
    if player_object.offset(player::CONTROL_POSITION).read::<i32>().is_none()
        || at(player::global::CONTROL_POSITION_PILOT.rva).read::<i32>().is_none()
    {
        return false;
    }
    read_pointer(player_object.offset(component::PARENT.offset)).is_some_and(|up| !up.is_null())
        && c_api::ship_around(player_object) != ship
}

/// At a secondary post of `ship` (pfoot_post_aboard).
pub fn post_aboard(player_object: Address, ship: Address) -> bool {
    aboard_at(player_object, ship, false)
}

/// X4's player, or the test's stand-in (pfoot_post_player).
pub fn post_player() -> Address {
    c_api::post_player()
}

/// At a secondary post of another player's ship (slots 2..N, resolved, alive) (pfoot_post_other).
fn post_other(player_object: Address) -> bool {
    let mut j = 2;
    while j <= c_api::slot_count() && j <= LAST_SLOT {
        if c_api::pilot_resolved(j) != 0
            && !c_api::pilot_object(j).is_null()
            && c_api::pilot_dead(j) == 0
            && post_aboard(player_object, c_api::pilot_object(j))
        {
            return true;
        }
        j += 1;
    }
    false
}

/// A secondary post of `ship` or of another player's ship counts as a post; any other ship's: it walks
/// (pfoot_at_post).
pub fn at_post(player_object: Address, ship: Address) -> bool {
    post_aboard(player_object, ship) || post_other(player_object)
}

/// The ship is docked or stored inside a container (station or carrier): no PlayerController yet
/// (pfoot_ship_docked_seat).
pub fn ship_docked_seat(ship: Address) -> bool {
    ship_docks(ship) || (STATE.ship_docks_test.get().is_none() && c_api::ship_inside(ship) != 0)
}

/// In the pilot's seat of `ship` while it docks: where X4's fast travel (Shift+D, the undock menu's
/// 'Go to Ship') puts its player, with no PlayerController (pfoot_docked_seat).
pub fn docked_seat(player_object: Address, ship: Address) -> bool {
    ship_docked_seat(ship) && aboard_at(player_object, ship, true)
}

/// The movement controller's vtable of `ship` (+0x200 movement controller, its first word); None unreadable.
fn controller_vtable(ship: Address) -> Option<Address> {
    let controller = read_pointer(ship.offset(positional::MOVEMENT_CONTROLLER))?;
    if controller.is_null() {
        return None;
    }
    read_pointer(controller)
}

/// The ship's movement controller is X4's docking or undocking one, which took its PlayerController
/// (pfoot_ship_docks).
pub fn ship_docks(ship: Address) -> bool {
    if let Some(answer) = c_api::ship_docks_test(ship) {
        return answer;
    }
    if ship.is_null() || base().is_null() {
        return false;
    }
    let Some(vtable) = controller_vtable(ship) else { return false };
    vtable == at(dock_movement_controller::global::VTABLE.rva)
        || vtable == at(undock_movement_controller::global::VTABLE.rva)
}

/// The ship holds X4's undocking controller; it keeps it after the undocking, as X4's undock routine gives a
/// PlayerController only to the ship of X4's own player (pfoot_ship_undocks).
pub fn ship_undocks(ship: Address) -> bool {
    if STATE.ship_docks_test.get().is_some() {
        return false;
    }
    if ship.is_null() || base().is_null() {
        return false;
    }
    controller_vtable(ship).is_some_and(|vtable| vtable == at(undock_movement_controller::global::VTABLE.rva))
}

#[cfg(test)]
mod tests {
    use super::pilot_seat_position;

    #[test]
    fn pilot_seat_position_rejects_zero_none_and_secondary_posts() {
        assert!(!pilot_seat_position(0, 0, -7));
        assert!(!pilot_seat_position(-7, -7, -7));
        assert!(!pilot_seat_position(249, 313, -7));
        assert!(!pilot_seat_position(-7, 313, -7));
        assert!(pilot_seat_position(313, 313, -7));
    }
}
