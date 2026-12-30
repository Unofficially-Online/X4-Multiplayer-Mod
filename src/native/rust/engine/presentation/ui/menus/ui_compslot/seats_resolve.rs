//! Which seats and airlocks a slot may use: its own ship's, a post aboard another, and the refused seat's reason
//! for the guard's row.
use x4::{Address, CText, data, image};

use super::c_api::{self, SLOTS};
use super::classes_read::{CLASS_AIRLOCK, CLASS_CONTROL, under};
use super::state::STATE;

/// The pilot's control position, as C reads it at X4B(pnat_base, PSLOT_PILOT_POSITION); None unreadable.
fn pilot_position(base: Address) -> Option<i32> {
    image::address_in(base, data::player::global::CONTROL_POSITION_PILOT.rva).read::<i32>()
}

/// The seat is one of the ship slot k stands in while that ship carries the one they flew last: the click names it
/// (PFOOT_SEAT_ABOARD), for it is not a seat of that docked ship (uics_seat_carried).
pub fn seat_carried(k: u32, component: Address) -> bool {
    let carrier = c_api::carrier(k);
    !carrier.is_null() && !component.is_null() && c_api::ship_of(component) == carrier
}

/// Slot k's click on a seat: NULL text (a seat click) when it may sit there, else why not (uics_seat_term).
/// Its own ship's seat while it walks; a secondary post or a pilot seat it may take on another ship of its faction.
pub fn seat_term(k: u32, class: u32, component: Address) -> CText {
    seat_term_at(k, class, component, STATE.call.seen_position.get())
}

/// Validate a picked chair without changing the position reported by the native action.
pub fn seat_term_at(k: u32, class: u32, component: Address, seen: i32) -> CText {
    if class != CLASS_CONTROL || !(2..=SLOTS).contains(&k) {
        return CText::of(c"class");
    }
    if c_api::own_walking() == 0 {
        return CText::of(c"not_walking");
    }
    if under(component, c_api::slot_ship(k)) {
        // the ship they flew last: theirs without a question (a lost one too), but not once they gave it to another player
        return if c_api::ship_given(k, c_api::slot_ship(k)) != 0 {
            CText::of(c"owner")
        } else {
            CText::NULL
        };
    }
    let here = if seat_carried(k, component) { c_api::carrier(k) } else { c_api::ship_here(k) };
    if here.is_null() {
        return CText::of(c"no_ship_here");
    }
    if !under(component, here) {
        return CText::of(c"elsewhere");
    }
    let pilot = match pilot_position(c_api::image_base()) {
        Some(pilot) if pilot != 0 => pilot,
        _ => return CText::of(c"pilot_position"),
    };
    if seen == 0 || seen == pilot {
        return if c_api::death_armed() != 0 { c_api::sit_term(k, here) } else { CText::of(c"death_off") };
    }
    if c_api::may_post(k, here) != 0 { CText::NULL } else { CText::of(c"post") }
}

/// A refused seat click's term in the guard's row: seat/<term>/pos<seen>.<pilot>/here<ship>/at<id>.
pub fn seat_note(term: CText, k: u32, component: Address) {
    // C reads into the locals and ignores a failure: a failed read may leave part of a value, as C's.
    let mut pilot = [0i32];
    let mut here = [0u64];
    let mut at = [0u64];
    let ship = if (2..=SLOTS).contains(&k) { c_api::ship_aboard(k) } else { Address::NULL };
    let base = c_api::image_base();
    if !base.is_null() {
        let _ =
            image::address_in(base, data::player::global::CONTROL_POSITION_PILOT.rva).read_slice(&mut pilot);
    }
    if !ship.is_null() {
        let _ = ship.offset(data::component::RUNTIME_ID.offset).read_slice(&mut here);
    }
    if !component.is_null() {
        let _ = component.offset(data::component::RUNTIME_ID.offset).read_slice(&mut at);
    }
    c_api::guard_detail_seat(term, STATE.call.seen_position.get(), pilot[0], here[0], at[0]);
}

/// The seat is on a ship a slot 2..N has as its own: its controlled ship or its seat's, not one they gave away
/// (uics_other_slot_seat).
pub fn other_slot_seat(component: Address) -> bool {
    let ship = if component.is_null() { Address::NULL } else { c_api::ship_of(component) };
    if ship.is_null() {
        return false;
    }
    let mut j = 2;
    while j <= SLOTS && j <= c_api::input_slot_count() {
        if ((c_api::input_slot_resolved(j - 1) != 0 && c_api::input_slot_object(j - 1) == ship)
            || (c_api::slot_seated(j) != 0 && c_api::slot_ship(j) == ship))
            && c_api::ship_given(j, ship) == 0
        {
            return true;
        }
        j += 1;
    }
    false
}

/// Slot 1's seat on another player's ship: a secondary post (not the pilot's) while X4's player is on foot.
pub fn post_aboard_ok() -> bool {
    let mut pilot = STATE.seams.pilot_position.get();
    if pilot == 0 {
        let base = c_api::image_base();
        if base.is_null() {
            return false;
        }
        match pilot_position(base) {
            Some(read) => pilot = read,
            None => return false,
        }
    }
    let seen = STATE.call.seen_position.get();
    if seen == 0 || pilot == 0 || seen == pilot {
        return false;
    }
    let seated = match STATE.seams.post_seated.get() {
        Some(test) => test(),
        None => c_api::canon_seated(),
    };
    seated == 0
}

/// Slot k's click is on an airlock of its own ship while it walks and may leave (uics_slot_airlock).
pub fn slot_airlock(k: u32, class: u32, component: Address) -> bool {
    if class != CLASS_AIRLOCK || !(2..=SLOTS).contains(&k) || c_api::vehicle_may(k) == 0 {
        return false;
    }
    under(component, c_api::slot_ship(k))
}
