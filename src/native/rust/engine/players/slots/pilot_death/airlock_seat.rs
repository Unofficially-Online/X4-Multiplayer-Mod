//! Common seat transitions for a voluntary exit, a room arrival and X4's dock action.
use x4::c::{c_int, flag};
use x4::data::component;
use x4::{Address, CText};

use super::pins_verify::{event, fail};
use super::types::PLAYER_SLOTS;
use super::{c_api, suit_entry, x4_needs};

/// A standing pilot changes ships without recording a flight control press.
pub fn seat(k: u32, runtime: u64, kind: CText, standing: bool) -> bool {
    if c_api::air_firing() != 0 {
        c_api::air_end_fire(k);
    }
    c_api::air_renew(k, runtime);
    if c_api::air_resolve(k) == 0 {
        return fail(CText::of(c"vehicle_unresolved"));
    }
    c_api::air_frame_off(k);
    if c_api::air_seat(k) == 0 {
        c_api::why_set(c_api::air_seat_why());
        return false;
    }
    c_api::air_place(k);
    if !standing && c_api::air_capturing() != 0 && c_api::capture_slot() == k && c_api::air_active() == 1 {
        c_api::air_space();
    }
    event(kind, k);
    true
}

/// Anchor ship for a suited board: the home ship while alive, else the destination room's live walkable ship.
pub fn board_ship(k: u32, room: Address, runtime: *mut u64, passenger: *mut c_int) -> Address {
    let runtime_out = Address::new(runtime as usize);
    let passenger_out = Address::new(passenger as usize);
    if !runtime_out.is_null() {
        runtime_out.store_plain(0u64);
    }
    if !passenger_out.is_null() {
        passenger_out.store_plain(0 as c_int);
    }
    let home = suit_entry::home(k);
    if !home.is_null() {
        if !runtime_out.is_null() {
            runtime_out.store_plain(c_api::air_home(k));
        }
        return home;
    }
    if !(2..=PLAYER_SLOTS).contains(&k) || room.is_null() {
        return Address::NULL;
    }
    let dest = c_api::air_ship_from(room);
    let suit = c_api::air_ship(k);
    if dest.is_null() || dest == suit {
        return Address::NULL;
    }
    let Some(id) = dest.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0) else {
        return Address::NULL;
    };
    if dest.offset(component::LIFECYCLE).read::<u8>() != Some(0) {
        return Address::NULL;
    }
    if !runtime_out.is_null() {
        runtime_out.store_plain(id);
    }
    if !passenger_out.is_null() {
        passenger_out.store_plain(1 as c_int);
    }
    dest
}

/// Seat slot k untaken onto a walkable ship without claiming pilot_slots[k - 1] (no-home passenger board).
pub fn seat_passenger(k: u32, ship: Address, kind: CText) -> bool {
    if c_api::air_firing() != 0 {
        c_api::air_end_fire(k);
    }
    c_api::air_clear_slot(k);
    c_api::air_frame_off(k);
    if c_api::air_seat_ship(k, ship) == 0 {
        c_api::why_set(c_api::air_seat_why());
        return false;
    }
    c_api::air_place(k);
    event(kind, k);
    true
}

/// Capture both fields before releasing the old ship or suit.
pub fn location(k: u32) -> (u64, u64) {
    let (mut object, mut room) = (0, 0);
    c_api::air_where(k, &mut object, &mut room);
    (object, room)
}

/// The old suit's control event uses its class even after the suit is gone.
pub fn control_class(suit: Address) -> u32 {
    let mut id = 0;
    let mut class = component::proposed::CLASS_NONE;
    c_api::air_control_of(suit, &mut id, &mut class);
    class
}

/// Disconnect the body before the old ship can take the player with it.
pub fn release_body(k: u32) -> bool {
    if c_api::air_release_body(k) == 0 {
        c_api::why_set(c_api::air_body_why());
        return false;
    }
    true
}

/// Preserve the seat's refusal reason.
pub fn release_seat(k: u32) -> bool {
    if c_api::air_release_seat(k) == 0 {
        c_api::why_set(c_api::air_seat_why());
        return false;
    }
    true
}

/// A missing time or unreadable table skips removal without failing the seat change.
pub fn remove(suit: Address) {
    let mut now = 0.0;
    if c_api::air_time(&mut now) != 0
        && let Some(table) = suit.read::<Address>().filter(|p| !p.is_null())
    {
        x4_needs::remove_airlock_suit(suit, table, now);
    }
}

/// Notify the room change before handing over controls and clearing the suit identity.
pub fn finish(k: u32, object: u64, room: u64, class: u32) {
    c_api::air_changed(k, object, room);
    c_api::air_control_left(k, object, class);
    c_api::air_control(k);
    c_api::air_returned(k);
    c_api::air_reset(k);
}

/// The untaken seat flag is scoped to the attempt, including a failed attempt.
pub fn board(k: u32, ship: Address, to: u64, other: bool) -> bool {
    let untaken = c_api::air_foot_armed() != 0 && c_api::air_docked(ship) != 0;
    c_api::air_untaken(flag(untaken));
    let kind = if other { CText::of(c"aboard") } else { CText::of(c"home") };
    let seated = seat(k, to, kind, false);
    c_api::air_untaken(0);
    seated
}
