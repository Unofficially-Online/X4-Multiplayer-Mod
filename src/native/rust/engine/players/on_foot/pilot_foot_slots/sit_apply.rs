//! Sitting down: a walking slot's seat click takes its ship's controls again (or seats it at a docked ship, a post, or
//! another own ship in the next pass); a docked slot whose ship is free again takes its controls in the pass.
use x4::data::{component, first_person_controller, player, walking_bank};
use x4::{Address, CText};

use super::c_api;
use super::chair_apply;
use super::docks_resolve::ship_docked;
use super::posts_apply::{sit_post, sit_post_aboard};
use super::ships_resolve::{carrier, may_post, may_sit, ship_aboard, ship_here};
use super::state::{STATE, bump, slot};
use super::take_apply::{Take, take};
use super::types::{FIRST_SLOT, LAST_SLOT, TOLD_ABOARD};
use super::{at, fail_with};

/// X4's pilot control position (runtime), read guarded; None unreadable or 0.
fn pilot_position() -> Option<i32> {
    c_api::pilot_position_at().read::<i32>().filter(|position| *position != 0)
}

/// The walk over at the slot's seat: FPC seated, first person off, the player's flag, the walk (both records).
fn end_walk(k: u32) {
    let walk = slot(k);
    walk.fpc.get().offset(first_person_controller::SEATED).store_plain::<u8>(1);
    at(walking_bank::global::FIRST_PERSON.rva).store_plain::<u8>(0);
    c_api::slot_player(k).offset(player::proposed::FIRST_PERSON_CONTROLS).store_plain::<u8>(0);
    walk.walking.set(0);
    c_api::set_slot_walking(k, 0);
}

/// A seat taken in the ship that carries slot k's own: counted, and a row of its own (pfslot_carrier_seat).
fn carrier_seat(k: u32, here: Address) {
    if here == carrier(k) {
        bump(&STATE.carrier_seats);
        c_api::death_event(CText::of(c"carrierseat"), k);
    }
}

/// Another ship than the seat's: a post there aboard, a seat change due in the pass, or nothing (foreign). None when
/// slot k stands in its seat's ship, or names no seat aboard the ship that carries it (pfslot_sit_down_at's first
/// block).
fn sit_elsewhere(k: u32, position: i32, told: i32) -> Option<bool> {
    let walk = slot(k);
    let here = if told == TOLD_ABOARD { ship_aboard(k) } else { ship_here(k) };
    if told == TOLD_ABOARD && here.is_null() {
        bump(&walk.ignored); // no longer aboard it: never another ship's seat instead
        bump(&STATE.foreign);
        return Some(true);
    }
    if !here.is_null() && position != 0 {
        let Some(pilot) = pilot_position() else {
            return Some(fail_with(c"slot_pilot_position"));
        };
        if position != pilot {
            if may_post(k, here) == 0 {
                bump(&walk.ignored);
                bump(&STATE.foreign);
                return Some(true);
            }
            carrier_seat(k, here);
            return Some(sit_post_aboard(k, position, here));
        }
    }
    if here.is_null() {
        // The ship they flew last, given to another player since: its chair is its new owner's to give.
        if c_api::ship_given(k, c_api::slot_ship(k)) == 0 {
            return None;
        }
        bump(&walk.ignored);
        bump(&STATE.foreign);
        return Some(true);
    }
    let id = if c_api::death_armed() != 0 && may_sit(k, here) {
        here.offset(component::RUNTIME_ID.offset).read::<u64>()
    } else {
        None
    };
    let Some(id) = id else {
        bump(&walk.ignored);
        bump(&STATE.foreign);
        return Some(true);
    };
    carrier_seat(k, here);
    walk.reseat.set(here);
    walk.reseat_id.set(id);
    Some(true) // the seat changes in the pass (reseat_apply)
}

/// Slot k sits down at the clicked seat's control position (0: the pilot's seat), as X4's own sit-down
/// (pfslot_sit_down_at). `told`: that seat as the clicking player's PC had it (pilot_helm's sit), 0 not told,
/// TOLD_ABOARD a seat of the ship they stand in, also where that ship carries the one they flew last.
/// False only on a failure.
pub fn sit_down_at(k: u32, position: i32, told: i32) -> bool {
    if let Some(answer) = sit_elsewhere(k, position, told) {
        return answer;
    }
    if c_api::slot_ship(k).is_null() {
        bump(&slot(k).ignored);
        return true;
    }
    // A seat the ship's NPC pilot holds: the NPC is told to leave, the player stays on foot (pilot_helm).
    if position != 0 {
        let Some(pilot) = pilot_position() else {
            return fail_with(c"slot_pilot_position");
        };
        if position != pilot {
            return sit_post(k, position);
        }
    }
    let walk = slot(k);
    if c_api::helm_sit(k, told) == 0 {
        if c_api::helm_failed() != 0 {
            return false;
        }
        bump(&walk.ignored);
        return true;
    }
    c_api::body_walk_home(k); // from another room: P_k under its seat's room again (no walk back)
    if ship_docked(c_api::slot_ship(k)) != 0 {
        // a docked ship's seat: no controller
        let Some(pilot) = pilot_position() else {
            return fail_with(c"slot_pilot_position");
        };
        c_api::slot_player(k).offset(player::CONTROL_POSITION).store_plain(pilot);
        c_api::seat_vector(k);
        end_walk(k);
        c_api::set_slot_docked(k, 1);
        c_api::set_slot_dock_checked(k, 1);
        bump(&walk.sat);
        bump(&STATE.dock_sits);
        c_api::vehicle_control(k, 1); // MD: its player took the controls, as X4 says it of a docked ship, too
        chair_apply::post(k, 0); // the chair plays as at X4's seat click (a failure stops after this pass)
        return true;
    }
    match take(k) {
        Take::Failed => return false,
        Take::Held => {
            bump(&walk.ignored);
            return true;
        }
        Take::Taken => {}
    }
    end_walk(k);
    bump(&walk.sat);
    c_api::vehicle_control(k, 1); // MD: its player took the ship's controls
    chair_apply::post(k, 0); // after the control events, as X4's sit-down: the chair plays
    true
}

/// A docked slot whose ship is free again takes its controls (the pass, every tick, outside every scope;
/// pfslot_undocked). False only on a failure.
pub fn undocked() -> bool {
    for k in FIRST_SLOT..=LAST_SLOT {
        let skip = c_api::slot_seated(k) == 0
            || c_api::slot_docked(k) == 0
            || c_api::slot_at_post(k) != 0
            || c_api::slot_walking(k) != 0
            || c_api::slot_dock_checked(k) == 0
            || c_api::pilot_dead(k) != 0
            || c_api::start_on_foot(k) != 0
            || ship_docked(c_api::slot_ship(k)) != 0;
        if skip {
            continue; // a post: its pilot's ship
        }
        if c_api::slot_enter(k) == 0 {
            return fail_with(c"slot_undock_scope");
        }
        let taken = take(k);
        if taken == Take::Taken {
            c_api::set_slot_docked(k, 0);
            bump(&STATE.dock_takes);
        }
        let left = c_api::slot_leave(k);
        if taken == Take::Failed {
            return false;
        }
        if left == 0 {
            return fail_with(c"slot_undock_leave");
        }
        if taken == Take::Taken {
            c_api::vehicle_control(k, 1); // MD: its player took the ship's controls
        }
    }
    true
}
