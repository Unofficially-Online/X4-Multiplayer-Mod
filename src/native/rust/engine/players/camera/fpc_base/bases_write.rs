//! The base X4 copies into a first-person controller: a seated player's seat anchor in place of this PC's
//! camera (the canonical player's and slot k's), else X4's own copy. The simulation reads this base.
use core::ffi::c_int;

use x4::data::first_person_controller as fpc_class;
use x4::{Address, Ordering};

use super::anchor_compute::anchor;
use super::c_api;
use super::places_find::{canonical_place, is_position_none, p1_lookup, seat_target, slot_of};
use super::state::STATE;
use super::types::{MODE_ON, Pose};

/// The pose into the controller's base (C's memcpy of 64 bytes, in order).
fn base_store(fpc: Address, base: &Pose) {
    let at = fpc.offset(fpc_class::BASE_POSE);
    for (i, value) in base.0.iter().enumerate() {
        at.offset(i * 4).store_plain(*value);
    }
}

/// The cockpit room of `ship`, None when unreadable (C's read_local of PSLOT_ROOM, NULL on failure).
fn cockpit_of(ship: Address) -> Address {
    ship.offset(c_api::PSLOT_ROOM).read::<Address>().unwrap_or(Address::NULL)
}

/// Slot k's controller: 1 its seat's anchor is its base; -1 its base stays (off its seat, no seat, a fault);
/// 0 X4's copy (observe) (fpcb_slot_base).
fn slot_base(fpc: Address, k: u32) -> c_int {
    STATE.slots.fetch_add(1, Ordering::SeqCst);
    if STATE.mode.get() != MODE_ON || STATE.seat.get().is_none() {
        return 0;
    }
    let player = c_api::slot_player(k);
    let ship = c_api::slot_ship(k);
    if c_api::slot_seated(k) == 0 || c_api::slot_walking(k) != 0 || ship.is_null() {
        return -1;
    }
    let Some(parent) = player.offset(x4::data::component::PARENT.offset).read::<Address>() else {
        return -1;
    };
    if parent.is_null() {
        return -1;
    }
    let Some(position) = player.offset(x4::data::player::CONTROL_POSITION).read::<c_int>() else {
        return -1;
    };
    let cockpit = cockpit_of(ship);
    if parent != ship && parent != c_api::slot_room(k) && parent != cockpit {
        return -1; // not at its seat
    }
    let mut base = Pose::anchor_start();
    let mut word = 0u64;
    let rng = c_api::rng_hold(&mut word);
    let mut found = anchor(ship, &mut base, parent, &position);
    let mut target = false;
    if !found {
        // The seat's own target (an L or XL bridge).
        if let Some(at) = seat_target(k).filter(|at| *at != ship) {
            found = anchor(at, &mut base, parent, &position);
            target = found;
        }
    }
    c_api::rng_back(rng, word);
    if !found {
        return -1;
    }
    base_store(fpc, &base);
    STATE.slot_seated.fetch_add(1, Ordering::SeqCst);
    if target {
        STATE.slot_target.fetch_add(1, Ordering::SeqCst);
    }
    1
}

/// Fallback verdict when no seat anchor was found for player 1: keep the base (-1) when seated aboard a
/// ship (never copy local camera), else run X4's copy (0).
fn p1_missing_anchor(at_own_ship: bool, has_occ_ship: bool) -> c_int {
    if at_own_ship || has_occ_ship { -1 } else { 0 }
}

/// The `fpcb_at_seat` flag stored for the UI camera from `p1_base`'s result: 1 only when a seat anchor was
/// written, never truthy on kept (-1) or X4's copy (0).
fn at_seat_flag(seated: c_int) -> c_int {
    if seated > 0 { 1 } else { 0 }
}

/// The canonical player's base: 1 its seat, -1 seated with no anchor (kept, never local camera), 0 X4's copy
/// (fpcb_p1_base).
fn p1_base(fpc: Address, p1: Address) -> c_int {
    let ship = c_api::canonical_ship();
    if STATE.mode.get() != MODE_ON || STATE.seat.get().is_none() {
        return 0;
    }
    let Some((parent, position)) = canonical_place(p1) else {
        return 0;
    };
    if is_position_none(position) {
        return 0; // on foot
    }
    let at_own_ship = !ship.is_null() && {
        let cockpit = cockpit_of(ship);
        parent == ship || parent == cockpit
    };
    let mut base = Pose::anchor_start();
    let mut word = 0u64;
    let rng = c_api::rng_hold(&mut word);
    let mut found = if at_own_ship { anchor(ship, &mut base, parent, &position) } else { false };
    let mut occ_ship = None;
    if !found {
        // An L/XL bridge seat of pilot_slots[0].object (ship answered none), or seated aboard another ship
        // (e.g. teleported to a docked ship or secondary post while pilot_slots[0].object still holds the
        // previous ship).
        let (found_ship, at) = p1_lookup(parent, position);
        occ_ship = found_ship;
        if let Some(other) = occ_ship.filter(|other| *other != ship) {
            found = anchor(other, &mut base, parent, &position);
        }
        if !found
            && let Some(target) = at.filter(|target| *target != ship && Some(*target) != occ_ship)
        {
            found = anchor(target, &mut base, parent, &position);
        }
    }
    c_api::rng_back(rng, word);
    if !found {
        return p1_missing_anchor(at_own_ship, occ_ship.is_some());
    }
    base_store(fpc, &base);
    STATE.seated.fetch_add(1, Ordering::SeqCst);
    1
}

/// 1: the controller got its seat as its base (the canonical player's or slot k's); -1: kept (never local
/// camera); 0: X4's copy (fpcb_seat_base).
pub fn seat_base(fpc: Address) -> c_int {
    let p1 = c_api::canonical_player();
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    let owns = !p1.is_null()
        && !fpc.is_null()
        && p1
            .offset(x4::data::positional::MOVEMENT_CONTROLLER)
            .read::<Address>()
            .is_some_and(|controller| controller == fpc);
    if !owns {
        let k = slot_of(fpc);
        return if k != 0 { slot_base(fpc, k) } else { 0 };
    }
    STATE.p1.fetch_add(1, Ordering::SeqCst);
    let seated = p1_base(fpc, p1);
    // Stored once, after: the UI may ask on another thread.
    c_api::at_seat_set(at_seat_flag(seated));
    seated
}

/// Before X4's copy: the seat when it is one, kept when seated with no anchor, else X4's own (fpcb_copy
/// without the call). True when X4's copy is to run.
pub fn copy_needed(fpc: Address) -> bool {
    let seat = seat_base(fpc);
    if seat > 0 {
        return false;
    }
    if seat < 0 {
        STATE.kept.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    STATE.original.fetch_add(1, Ordering::SeqCst);
    true
}

#[cfg(test)]
mod tests {
    use super::{at_seat_flag, p1_missing_anchor};

    #[test]
    fn seated_player_never_falls_back_to_local_camera() {
        assert_eq!(p1_missing_anchor(false, false), 0);
        assert_eq!(p1_missing_anchor(true, false), -1);
        assert_eq!(p1_missing_anchor(false, true), -1);
        assert_eq!(p1_missing_anchor(true, true), -1);
    }

    #[test]
    fn ui_at_seat_flag_is_true_only_when_anchor_was_written() {
        assert_eq!(at_seat_flag(1), 1);
        assert_eq!(at_seat_flag(0), 0);
        assert_eq!(at_seat_flag(-1), 0);
    }
}
