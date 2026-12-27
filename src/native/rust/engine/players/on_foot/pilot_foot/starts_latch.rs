//! take+1: a save made at a post, docked in the pilot's seat, or on foot starts slot 1 in that state.
use x4::data::{component, player, player_controller, walking_bank};
use x4::{Address, CText};

use super::bank_compute;
use super::posts_resolve::{
    aboard_at, at_post, in_pilot_seat, moved_out, post_aboard, post_player, ship_docked_seat,
};
use super::state::{STATE, count};
use super::types::FootState;
use super::{at, base, c_api, read_pointer};

/// Slot 1's new state from tick `tick` on, with its stage.
fn take(state: FootState, tick: u64, stage: &'static core::ffi::CStr) {
    STATE.state.set(state);
    STATE.transition_tick.set(tick);
    STATE.stage.set(CText::of(stage));
}

/// A save made at a secondary post of the stock slot's ship, or of a ship another player flies, starts there as it was
/// (check_resolve's rule): true = POST taken (pfoot_post_start). Until 25 Dec only its own ship's: every PC stopped at the
/// take of a game saved while player 1 sat as a guest in another player's ship.
pub fn post_start(tick: u64, controller: Address, ship: Address) -> bool {
    let player = post_player();
    if !STATE.armed.is_set() || !controller.is_null() || ship.is_null() || !at_post(player, ship) {
        return false;
    }
    take(FootState::POST, tick, c"post");
    count(&STATE.posts);
    if !post_aboard(player, ship) {
        count(&STATE.posts_other);
    }
    true
}

/// A save made in the pilot's seat of a docked ship starts docked; the undocking's PlayerController is adopted
/// later: true = DOCKED taken (pfoot_docked_start).
pub fn docked_start(tick: u64, controller: Address, ship: Address) -> bool {
    if !STATE.armed.is_set()
        || !controller.is_null()
        || ship.is_null()
        || !ship_docked_seat(ship)
        || !aboard_at(post_player(), ship, true)
    {
        return false;
    }
    take(FootState::DOCKED, tick, c"docked");
    count(&STATE.docked_starts);
    true
}

/// A save made on foot starts walking (FirstPersonController, no PlayerController, the same on every PC):
/// true = WALKING taken (pfoot_walking_start); a shipless start walks with no ship. So does one who sits at a post of a ship
/// that no player flies, as while playing (at_post). A save made where a script had put the player into another ship's
/// room still has the pilot's position, and X4 loads it: the state that move left (moved_out).
pub fn walking_start(tick: u64, controller: Address, ship: Address) -> bool {
    // A shipless start (slot 1's saved ID the placeholder, no ship yet: Queen's Herald, Stranded, Boso) is
    // the state a slot 1 whose ship was lost while it walked is in, until it sits down in a ship
    // (check_resolve's Adopt).
    let player_object = post_player();
    if STATE.armed.is_set()
        && controller.is_null()
        && !player_object.is_null()
        && !base().is_null()
        && in_pilot_seat(player_object)
        && moved_out(player_object, ship)
    {
        take(FootState::DOCKED, tick, c"moved");
        STATE.script_seat.set(true);
        count(&STATE.moved_outs);
        return true;
    }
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
    if position != none && (position == 0 || in_pilot_seat(player_object) || at_post(player_object, ship)) {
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
    // A save written while 0x2f4b7e0 was 1 (e.g. a seated slot 2..N host) made Player::Load
    // (0x6fbae5 / 0x6fbb03) set controls-enabled and increment PFOOT_COUNTER for a walking slot 1.
    // Release that spurious +1 once on load (preserving any other open menu hold).
    if STATE.load_enabled.is_set() {
        STATE.load_enabled.set(false);
        let counter = at(walking_bank::global::SEAT_COUNT.rva);
        if let Some(was) = counter.read::<u32>()
            && was != 0
        {
            counter.store_plain::<u32>(was - 1);
        }
        if c_api::capture_slot() < 2 {
            let enabled = at(player_controller::global::INPUT_CONTROLS_STARTED.rva);
            if enabled.read::<u8>().is_some_and(|v| v != 0) {
                enabled.store_plain::<u8>(0);
            }
        }
    }
    count(&STATE.walking_starts);
    true
}
