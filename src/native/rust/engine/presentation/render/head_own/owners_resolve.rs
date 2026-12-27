//! Whose head: this client's own slot, the slot a PlayerController belongs to, whose head X4 makes now, and whether a
//! head's controller can still be asked.
use x4::data::{navigation_controller, positional, universe};
use x4::{Address, os};

use super::c_api;
use super::state::STATE;

/// This client's own slot: a C test's, else the capture slot, else 1 (hown_own).
pub fn own() -> u32 {
    let test = STATE.own_test.get();
    if test != 0 {
        return test;
    }
    let capture = c_api::capture_slot();
    if capture != 0 { capture } else { 1 }
}

/// The slot whose PlayerController `controller` is: k a slot's, 1 X4's own player's (the controller of slot 1's ship),
/// 0 none (hown_slot_of). Another player can fly slot 1's ship: its records go first, and this client's own player at
/// that ship's controls keeps a head whose controller the records do not have yet.
pub fn slot_of(controller: Address) -> u32 {
    if controller.is_null() {
        return 0;
    }
    let of = c_api::slot_of_controller(controller);
    if of != 0 {
        return of;
    }
    let ship = if c_api::slot_count() >= 1 { c_api::canonical_ship() } else { Address::new(0) };
    if ship.is_null() || ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>() != Some(controller) {
        return 0;
    }
    let own_slot = own();
    if own_slot != 1 && c_api::at_helm(own_slot, ship) != 0 { own_slot } else { 1 }
}

/// X4's own player is the universe's player: inside slot k's scope somebody lent it to X4 for a call (the camera hung
/// back to the cockpit, perf/space_guard/view_player.rs), and what X4 does then it does for player 1.
fn first_player_lent() -> bool {
    let first = c_api::canonical_player();
    let universe_at = c_api::universe_now();
    !first.is_null()
        && !universe_at.is_null()
        && universe_at.offset(universe::PLAYER.offset).read::<Address>() == Some(first)
}

/// Whose head: the controller's slot `of` where it is known, else the open scope's, but player 1's outside every scope
/// and while player 1 is lent to X4 (a new controller is in no record yet).
fn whose(of: u32, scope: u32, lent: impl FnOnce() -> bool) -> u32 {
    if of != 0 {
        of
    } else if scope == 0 || lent() {
        1
    } else {
        scope
    }
}

/// Whose head X4 makes now (hown_maker). Only the frame thread's scope counts.
pub fn maker(controller: Address) -> u32 {
    let scope = if os::thread_id() == c_api::ui_thread() { c_api::scope_slot() } else { 0 };
    whose(c_api::slot_of_controller(controller), scope, first_player_lent)
}

/// A controller with this vtable (X4's for a slot's copy) and this pathing state can be asked. At its end X4 puts the
/// base class's table in and clears the state, then the memory is anybody's.
fn stands(class: usize, vtable: usize, state: usize) -> bool {
    (class == 0 || vtable == class) && state != 0
}

/// The head's `controller` lives: X4's pose may read through it (hown_lives).
pub fn lives(controller: Address) -> bool {
    let (Some(vtable), Some(state)) =
        (controller.read::<usize>(), controller.offset(navigation_controller::STATE_SLOTS).read::<usize>())
    else {
        return false;
    };
    stands(STATE.controller_vtable.get(), c_api::stock_vtable(vtable), state)
}

#[cfg(test)]
/// The two decisions, without a loaded game.
mod tests {
    use super::*;

    /// Player 2 teleports while player 1 flies (a players' game on 0.29.4): X4 hangs the camera with player 1 lent to it and
    /// asks for a head for player 1's controller inside slot 2's scope. It is player 1's.
    #[test]
    fn a_head_made_for_the_lent_first_player_is_player_ones() {
        for scope in 2..=8 {
            assert_eq!(whose(0, scope, || true), 1);
        }
    }

    /// A slot's new controller, not in the records yet, is the scope's; a known one is its own slot's in any scope;
    /// outside every scope X4 acts for player 1.
    #[test]
    fn the_records_go_before_the_scope() {
        assert_eq!(whose(0, 2, || false), 2);
        assert_eq!(whose(3, 2, || false), 3);
        assert_eq!(whose(3, 2, || true), 3);
        assert_eq!(whose(3, 0, || true), 3);
        assert_eq!(whose(0, 0, || false), 1);
    }

    /// An ended controller is told by its table or its empty state, each alone.
    #[test]
    fn an_ended_controller_cannot_be_asked() {
        assert!(stands(0x100, 0x100, 0x50));
        assert!(!stands(0x100, 0x200, 0x50));
        assert!(!stands(0x100, 0x100, 0));
        assert!(!stands(0x100, 0, 0));
        assert!(stands(0, 0x200, 0x50));
        assert!(!stands(0, 0x200, 0));
    }
}
