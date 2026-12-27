//! Whose head: this client's own slot, the slot a PlayerController belongs to, and whose head X4 makes now.
use x4::data::{navigation_controller, positional};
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

/// The slot whose PlayerController `controller` is: 1 X4's own player's (the controller of slot 1's ship), k a
/// slot's, 0 none (hown_slot_of).
pub fn slot_of(controller: Address) -> u32 {
    let ship = if c_api::slot_count() >= 1 { c_api::canonical_ship() } else { Address::new(0) };
    if controller.is_null() {
        return 0;
    }
    if !ship.is_null()
        && ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>().is_some_and(|c1| c1 == controller)
    {
        return 1;
    }
    c_api::slot_of_controller(controller)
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

/// Whose head X4 makes now: the frame thread's open slot scope, else the controller's slot, else X4's own
/// player's (hown_maker).
pub fn maker(controller: Address) -> u32 {
    let scope = if os::thread_id() == c_api::ui_thread() { c_api::scope_slot() } else { 0 };
    let of = c_api::slot_of_controller(controller);
    if scope != 0 {
        scope
    } else if of != 0 {
        of
    } else {
        1
    }
}

#[cfg(test)]
/// The guard's decision, without a loaded game.
mod tests {
    use super::*;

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
