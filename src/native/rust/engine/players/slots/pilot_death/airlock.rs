//! Airlock keys and requests, seat changes, and selection of an unoccupied player ship.
use x4::c::flag;
use x4::data::component;
use x4::data::input::proposed::{ACTION_DOCK, ACTION_GET_UP, ACTION_UNDOCK};
use x4::{Address, CText};

use super::c_api;
use super::pins_verify::event;
use super::types::PLAYER_SLOTS;

/// An extra player in a suit can return independently of the current suit option.
pub fn suited(k: u32) -> bool {
    c_api::armed() != 0
        && k >= 2
        && k <= c_api::slot_count()
        && c_api::slot_out(k) == 2
        && c_api::air_dead(k) == 0
}

/// Record the dock attempt for a suited player but let X4 handle that key.
pub fn home_key(k: u32, id: u32) -> i32 {
    if !matches!(id, ACTION_GET_UP | ACTION_DOCK | ACTION_UNDOCK) {
        return 0;
    }
    if suited(k) {
        if id == ACTION_GET_UP {
            return 1;
        }
        c_api::air_attempt(k, c_api::issued());
        return 0;
    }
    if id != ACTION_GET_UP && k >= 2 && k <= c_api::slot_count() && walking(k) {
        return if id == ACTION_UNDOCK { c_api::air_undock(k) } else { 1 };
    }
    0
}

/// Expose the saved ship only while its pilot is outside.
pub fn home(k: u32) -> u64 {
    if suited(k) { c_api::air_home(k) } else { 0 }
}

/// A negative reading clears the range flag, but its value is still recorded.
pub fn range(k: u32, meters: f64) -> bool {
    if !suited(k) || !meters.is_finite() {
        return false;
    }
    c_api::air_range(k, flag(meters >= 0.0), meters);
    true
}

/// A walk still needs its owning seat for an airlock request.
pub fn walking(k: u32) -> bool {
    c_api::seated(k) != 0 && c_api::air_walking(k) != 0
}

/// Only a live, unstranded extra pilot on foot can start a new request.
pub fn may(k: u32) -> bool {
    c_api::armed() != 0
        && c_api::suit() != 0
        && k >= 2
        && k <= c_api::slot_count()
        && c_api::air_dead(k) == 0
        && c_api::slot_lost(k) == 0
        && c_api::slot_out(k) == 0
        && walking(k)
}

/// Ask for a suit and allow the mission director time to report its identity.
pub fn ask(k: u32, tick: u64) -> bool {
    if !may(k) {
        return false;
    }
    c_api::air_request(k, tick.wrapping_add(c_api::air_lag()));
    event(CText::of(c"out"), k);
    true
}

/// A ship needs a nonzero runtime ID even for a comparison by address.
fn identity(ship: Address) -> Option<u64> {
    ship.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0)
}

/// The runtime ID of the ship slot k would go into a suit from: the one it stands in, else its own (pvehk_leaves).
pub fn leaves(k: u32) -> Option<u64> {
    let ship = if walking(k) { c_api::air_leaves(k) } else { Address::NULL };
    if ship.is_null() { None } else { identity(ship) }
}

/// Only another slot's pilot at the controls blocks the ship; a walker aboard leaves the seat free.
pub fn others_ship(k: u32, ship: Address) -> bool {
    if ship.is_null() || identity(ship).is_none() {
        return false;
    }
    (1..=c_api::slot_count().min(PLAYER_SLOTS)).any(|j| j != k && c_api::air_at_controls(j, ship) != 0)
}

/// Select a ship outside the suit and the home path, with matching ownership and free controls.
pub fn aboard_of(k: u32, ship: Address, home: Address) -> Option<Address> {
    let suit = c_api::air_ship(k);
    if ship.is_null() || ship == home || suit.is_null() || ship == suit || c_api::air_under(ship, suit) != 0 {
        return None;
    }
    identity(ship)?;
    if c_api::air_owner_override() == 0 && c_api::air_same_owner(ship, suit) == 0 {
        return None;
    }
    if c_api::air_owner_override() != 0 && c_api::air_owned(ship) == 0 {
        return None;
    }
    if others_ship(k, ship) {
        return None;
    }
    Some(ship)
}

/// The test override gets the room even when the arrival carried no room pointer.
pub fn aboard(k: u32, room: Address, home: Address) -> Address {
    if c_api::air_aboard_override() != 0 {
        return c_api::air_board_target(k, room);
    }
    if room.is_null() {
        return Address::NULL;
    }
    aboard_of(k, c_api::air_ship_from(room), home).unwrap_or(Address::NULL)
}
