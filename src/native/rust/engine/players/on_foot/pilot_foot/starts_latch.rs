//! take+1: a save made at a post, docked in the pilot's seat, or on foot starts slot 1 in that state.
use x4::data::{component, player};
use x4::{Address, CText};

use super::bank_compute;
use super::posts_resolve::{aboard_at, post_aboard, post_player, ship_docks};
use super::state::{STATE, count};
use super::types::FootState;
use super::{at, base, c_api, read_pointer};

/// Slot 1's new state from tick `tick` on, with its stage.
fn take(state: FootState, tick: u64, stage: &'static core::ffi::CStr) {
    STATE.state.set(state);
    STATE.transition_tick.set(tick);
    STATE.stage.set(CText::of(stage));
}

/// A save made at a secondary post of the stock slot's ship starts there: true = POST taken (pfoot_post_start).
pub fn post_start(tick: u64, controller: Address, ship: Address) -> bool {
    if !STATE.armed.is_set() || !controller.is_null() || ship.is_null() || !post_aboard(post_player(), ship) {
        return false;
    }
    take(FootState::POST, tick, c"post");
    count(&STATE.posts);
    true
}

/// A save made in the pilot's seat of a docked ship starts docked; the undocking's PlayerController is adopted
/// later: true = DOCKED taken (pfoot_docked_start).
pub fn docked_start(tick: u64, controller: Address, ship: Address) -> bool {
    if !STATE.armed.is_set()
        || !controller.is_null()
        || ship.is_null()
        || !ship_docks(ship)
        || !aboard_at(post_player(), ship, true)
    {
        return false;
    }
    take(FootState::DOCKED, tick, c"docked");
    count(&STATE.docked_starts);
    true
}

/// A save made on foot starts walking (FirstPersonController, no PlayerController, the same on every PC):
/// true = WALKING taken (pfoot_walking_start); a shipless start walks with no ship.
pub fn walking_start(tick: u64, controller: Address, ship: Address) -> bool {
    // A shipless start (slot 1's saved ID the placeholder, no ship yet: Queen's Herald, Stranded, Boso) is
    // the state a slot 1 whose ship was lost while it walked is in, until it sits down in a ship
    // (check_resolve's Adopt).
    let player_object = post_player();
    if !STATE.armed.is_set()
        || !controller.is_null()
        || (ship.is_null() && c_api::shipless_first() == 0)
        || player_object.is_null()
        || base().is_null()
    {
        return false;
    }
    let Some(position) = player_object.offset(player::CONTROL_POSITION).read::<i32>() else { return false };
    let Some(none) = at(player::global::CONTROL_POSITION_NONE.rva).read::<i32>() else { return false };
    if position != none {
        return false;
    }
    match read_pointer(player_object.offset(component::PARENT.offset)) {
        Some(room) if !room.is_null() => {}
        _ => return false,
    }
    take(FootState::WALKING, tick, c"walking");
    if !STATE.on.is_set() {
        bank_compute::canonicalize(0);
    }
    count(&STATE.walking_starts);
    true
}
