//! A destroyed ship can kill a seated player or strand a walking one. Preserve each path's release order.
use x4::data::component;
use x4::{Address, CText};

use super::c_api::{self, PilotSlot};
use super::pins_verify::{event, fail};
use super::x4_needs;

/// Ticks between the respawn request and seating the player.
pub const SEAT_LAG: u64 = 15;
/// Wait for the suit identity from the mission director.
pub const SUIT_LAG: u64 = 5;
/// The suit rule's stay bit (native_gate_pilot_death_stay): a death leaves the player alive in its spacesuit
/// where it died, as X4's own player after its eject; no new ship at the session's start.
pub const SUIT_STAY: i32 = 4;

/// The suit rule holds the stay bit: a dead player lives on in its suit at the place of the death.
pub fn stays() -> bool {
    c_api::suit() & SUIT_STAY != 0
}

/// Slot k is currently alive and flying a spacesuit (slot 1: pveh_in_suit; slots 2..N: out == 2).
pub fn in_active_suit(k: u32) -> bool {
    if c_api::armed() == 0 || k == 0 || k > c_api::slot_count() {
        return false;
    }
    if c_api::entry_dead(k) != 0 || c_api::slot_lost(k) != 0 {
        return false;
    }
    if k == 1 { c_api::in_suit() != 0 } else { c_api::slot_out(k) == 2 }
}

/// Pure decision helper: whether a slot dying now skips spacesuit stay and goes straight to ship respawn.
pub fn should_skip_stay(in_suit_now: bool, no_stay: bool) -> bool {
    in_suit_now || no_stay
}

/// A ship must have been seen before its disappearance or near-zero hull counts as death. A ship X4 takes away
/// with its hull whole, as a script's destroy order does, is dying from then on: its life byte is no longer 0
/// while the registry still knows it.
pub fn dying(slot: *const PilotSlot) -> bool {
    if c_api::pilot_seen(slot) == 0 {
        return false;
    }
    let found = c_api::pilot_found(slot);
    if found.is_null() {
        return true;
    }
    if found.offset(component::LIFECYCLE).read::<u8>().is_some_and(|life| life != 0) {
        return true;
    }
    let hull = found.offset(component::proposed::HULL).read::<f64>();
    hull.is_some_and(|h| h.abs() < x4_needs::hull_epsilon())
}

/// Even a failed body release must identify the subsystem that refused it.
pub fn release_body(k: u32) -> bool {
    if c_api::release_body(k) == 0 {
        c_api::why_set(c_api::body_why());
        return false;
    }
    true
}

/// Preserve the seat owner's reason on release failure.
pub fn release_seat(k: u32) -> bool {
    if c_api::release_seat(k) == 0 {
        c_api::why_set(c_api::seat_why());
        return false;
    }
    true
}

/// End active firing against the supplied pilot before clearing its per-slot state.
pub fn end_fire(slot: *mut PilotSlot, k: u32) {
    if c_api::fire_armed() != 0 {
        c_api::fire_end(slot, k);
        c_api::fire_clear(k);
    }
}

/// The old controller must still belong to the same live ship to release it normally.
fn end_seat(k: u32, slot: *mut PilotSlot) -> bool {
    if !release_body(k) {
        return false;
    }
    if c_api::seated(k) == 0 {
        return true;
    }
    if c_api::pilot_found(slot) == c_api::occupied_ship(k)
        && c_api::occupied_ship(k).offset(component::LIFECYCLE).read::<u8>() == Some(0)
        && c_api::controller_present(k) == 1
    {
        if !release_seat(k) {
            return false;
        }
        c_api::released_add();
    } else {
        c_api::retire(k);
        c_api::retired_add();
    }
    true
}

/// Reset this player's flight switches and return a selected view to its home anchor.
fn leave_view(k: u32) {
    c_api::frame_off(k);
    if k == c_api::view_slot() {
        c_api::anchor_home();
        c_api::clear_target();
    }
}

/// Mark the pilot unresolved and record the tick for both a death and a stranded extra slot.
fn mark_dead(k: u32, tick: u64) {
    c_api::pilot_clear(k);
    c_api::dead_set(c_api::dead() | (1 << (k - 1)));
    c_api::mark_dead(k, tick);
}

/// A zero delay leaves the existing request times untouched.
fn schedule(k: u32, tick: u64) {
    if c_api::delay() != 0 {
        let create = tick.wrapping_add(u64::from(c_api::delay()));
        c_api::respawn_ticks(k, create, create.wrapping_add(SEAT_LAG));
    }
}

/// Stop the flight replay before clearing the first player's ship and any pending get-up.
fn leave_first(tick: u64) -> bool {
    if c_api::flying() != 0 {
        let mut now = 0.0;
        if c_api::death_time(&mut now) == 0 {
            return fail(CText::of(c"die_time"));
        }
        c_api::replay_off(now);
    }
    c_api::first_off();
    c_api::void_leave(tick);
    true
}

/// Save the cause ship before any release can fail, then record death and a possible suit request.
pub fn die(k: u32, tick: u64) -> bool {
    let slot = c_api::pilot(k);
    let in_suit_now =
        if k == 1 { c_api::in_suit() != 0 } else { c_api::slot_out(k) == 2 || c_api::slot_in_suit(k) != 0 };
    let skip_stay = should_skip_stay(in_suit_now, c_api::slot_no_stay(k) != 0);
    c_api::cause_ship_set(k, c_api::slot_runtime(k));
    if k == 1 {
        if !leave_first(tick) {
            return false;
        }
        c_api::vehicle_suit(0);
        c_api::suit_due_clear(1); // a new death of slot 1 may ask for its own suit again (respawn::stay_first)
    } else {
        let suit = c_api::occupied_ship(k);
        let suit_live = in_suit_now
            && !suit.is_null()
            && c_api::pilot_found(slot) == suit
            && suit.offset(component::LIFECYCLE).read::<u8>() == Some(0);
        if !end_seat(k, slot) {
            return false;
        }
        if suit_live {
            let mut now = 0.0;
            if c_api::death_time(&mut now) != 0
                && let Some(table) = suit.read::<Address>().filter(|p| !p.is_null())
            {
                x4_needs::remove_suit(suit, table, now);
            }
        }
        if in_suit_now {
            c_api::suited_set(k, 0);
            c_api::air_cancel_due(k);
            c_api::air_returned(k);
            c_api::air_reset(k);
            c_api::air_clear_arrival(k);
        }
        leave_view(k);
    }
    end_fire(slot, k);
    mark_dead(k, tick);
    c_api::death_count(k);
    c_api::suit_die_clear(k);
    c_api::no_stay_set(k, u32::from(skip_stay));
    schedule(k, tick);
    event(CText::of(c"die"), k);
    if c_api::suit() != 0 && k >= 2 && !skip_stay {
        c_api::request_suit(k, tick.wrapping_add(SUIT_LAG));
        event(CText::of(c"suit"), k);
    }
    true
}

/// A docked player or one at a post still counts as aboard.
pub fn off_seat(k: u32, controller: *const u8) -> bool {
    if k == 1 {
        return c_api::foot_armed() != 0 && c_api::away_from_seat() != 0 && controller.is_null();
    }
    c_api::seated(k) != 0 && c_api::walking(k) != 0
}

/// A walking slot lets go of its parked ship and stays where it stands: a walker without a ship. False and
/// nothing changed when it stands in that ship.
pub fn walks_on(k: u32, slot: *mut PilotSlot) -> bool {
    let ship = c_api::seat_ship(k);
    if c_api::walking(k) == 0
        || ship.is_null()
        || c_api::air_under(c_api::place_at(k), ship) != 0
        || c_api::given_let_go(k) == 0
    {
        return false;
    }
    end_fire(slot, k); // the triggers it held on that ship's guns
    c_api::air_clear_slot(k);
    c_api::air_frame_off(k);
    true
}

/// A lost asset leaves a player who stands somewhere else walking. A player from 2 on who stands in it needs a
/// new seat but no death count; with the stay bit they go into a suit at the place of the loss, as a death's.
pub fn lose(k: u32, tick: u64) -> bool {
    let slot = c_api::pilot(k);
    c_api::cause_ship_set(k, c_api::slot_runtime(k));
    end_fire(slot, k);
    c_api::loss_count(k);
    event(CText::of(c"lost"), k);
    if k == 1 {
        c_api::native_ship_set(Address::NULL);
        return true;
    }
    // It stands somewhere else: it walks on as X4's player does, unless its place goes in the same step.
    if walks_on(k, slot) && c_api::slot_ship_dying(k) == 0 {
        c_api::slot_lost_clear(k);
        event(CText::of(c"walkson"), k);
        return true;
    }
    c_api::foot_lose(k);
    if !release_body(k) || !release_seat(k) {
        return false;
    }
    leave_view(k);
    mark_dead(k, tick);
    schedule(k, tick);
    if stays() {
        c_api::request_suit(k, tick.wrapping_add(SUIT_LAG));
        event(CText::of(c"suit"), k);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::should_skip_stay;

    #[test]
    fn suit_death_or_no_stay_skips_stay() {
        assert!(!should_skip_stay(false, false));
        assert!(should_skip_stay(true, false));
        assert!(should_skip_stay(false, true));
        assert!(should_skip_stay(true, true));
    }
}
