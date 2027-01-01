//! The pass of every admitted step: each slot's death, loss, airlock and respawn, first in the pass.
use x4::data::{player_controller, space_suit};
use x4::{Address, CText, image};

use super::c_api::{self, PilotSlot};
use super::pins_verify::{event, fail};
use super::types::{CREATING, DEAD};
use super::{airlock_pass, dock_poll, dying, guard_install, respawn, suit_launch, vehicle1, wreck};
use crate::perf::sector_owner::arrivals;

/// What a slot's turn asks of the pass: go on with the next slot, or end the pass refused.
enum Turn {
    /// On with the next slot.
    Next,
    /// The pass ends refused (the session stops).
    Refused,
}

/// The whole pass: false when the session must stop (the stage and why say what).
pub fn pass(tick: u64, controller: Address) -> bool {
    let take = c_api::window_take();
    if c_api::failed() != 0 {
        return fail(c_api::why());
    }
    if c_api::guard_installed() == 0 && !guard_install::install() {
        return fail(CText::of(c"guard_install"));
    }
    if c_api::guard_intact() == 0 {
        return fail(CText::of(c"guard_lost"));
    }
    if tick <= take.wrapping_add(1) || tick > c_api::window_stop() {
        return true;
    }
    let mut k = 1;
    while k <= c_api::slot_count() {
        // the count and the mask are read for every slot, as C's loop does
        if (c_api::slot_mask() >> (k - 1)) & 1 != 0
            && counted(k, tick)
            && let Turn::Refused = slot_turn(k, tick, take, controller)
        {
            return false;
        }
        k += 1;
    }
    c_api::stage_set(if c_api::dead() != 0 { CText::of(c"dead") } else { CText::of(c"live") });
    true
}

/// A slot the pass looks at: enrolled, and an absent one (hot join) once seated, dead, or awaiting lost-ship respawn.
fn counted(k: u32, tick: u64) -> bool {
    c_api::slot_enrolled(k, tick) != 0
        && (c_api::slot_absent(k) == 0
            || c_api::seated(k) != 0
            || c_api::entry_dead(k) != 0
            || c_api::absent_lost_has(k) != 0)
}

/// One slot's turn of the pass, in C's order.
fn slot_turn(k: u32, tick: u64, take: u64, controller: Address) -> Turn {
    let slot = c_api::pilot(k);
    let death = c_api::death_record(k);
    if k >= 2 && c_api::absent_lost_has(k) != 0 {
        c_api::absent_lost_drop(k);
        c_api::no_stay_set(k, 1);
        if !dying::die(k, tick) {
            return Turn::Refused;
        }
        if c_api::delay() != 0 {
            c_api::respawn_ticks(k, tick, tick.wrapping_add(dying::SEAT_LAG));
        }
        event(CText::of(c"respawn"), k);
    }
    suit_launch::watch(k, tick);
    if k == 1 && tick == take.wrapping_add(2) {
        suit_at_start(tick, controller);
    }
    if k == 1 {
        c_api::first_travel(tick);
    }
    if k >= 2 && c_api::start_kind(k) != 0 && c_api::start_pass(k, tick) == 0 {
        return Turn::Refused;
    }
    if !suit_die_turn(k, tick) {
        return Turn::Refused;
    }
    if !player_killed_turn(k, tick) {
        return Turn::Refused;
    }
    if k == 1 && vehicle1::left(slot, death, tick, controller.as_c()) {
        return Turn::Next; // out of its spacesuit by a teleport into a ship: no death
    }
    if k == 1 && aboard_due(k, tick, controller) {
        let _ = vehicle1::aboard(slot, death); // ...and on foot in a ship by now
    }
    if k >= 2 && c_api::slot_out(k) == 2 && dying::stays() {
        home_gone(k);
    }
    if k >= 2 && c_api::entry_dead(k) == 0 && c_api::slot_lost(k) == 0 && c_api::slot_out(k) == 2 {
        dock_poll::poll(k);
    }
    if k >= 2 && c_api::slot_out(k) == 2 {
        match airlock_pass::taken(k, tick) {
            taken if taken < 0 => return Turn::Refused,
            0 => {}
            _ => return Turn::Next, // X4 took it home
        }
    }
    given_turn(k, slot);
    if !alive_turn(k, tick, slot, controller) {
        return Turn::Refused;
    }
    if k >= 2 && c_api::slot_out(k) != 0 && airlock_pass::pass(k, tick) == 0 {
        return Turn::Refused; // through the airlock: into its suit, home again
    }
    if c_api::entry_dead(k) == 0 {
        if c_api::slot_suit_die_tick(k) != 0 && c_api::delay() != 0 {
            arrivals::comes_back(k); // its suit ends in some steps, and then a new ship comes
        } else {
            arrivals::lives(k);
        }
        return Turn::Next;
    }
    dead_turn(k, tick, controller)
}

/// A save with X4's player in its own suit: slot 1 is in it from the start, as after an eject.
fn suit_at_start(tick: u64, controller: Address) {
    let ship = c_api::native_ship();
    if c_api::in_suit() != 0 || c_api::entry_dead(1) != 0 || c_api::slot_lost(1) != 0 {
        return;
    }
    if controller.is_null() || ship.is_null() || !flies_suit(controller, ship) {
        return;
    }
    c_api::vehicle_suit(1);
    event(CText::of(c"suit1"), 1);
    suit_launch::start(1, ship, tick);
}

/// X4's controller flies `ship`, and `ship` is a spacesuit (its class table is the suit's).
fn flies_suit(controller: Address, ship: Address) -> bool {
    let flown = controller.offset(player_controller::proposed::CONTROLLED.offset).read::<Address>();
    if flown != Some(ship) {
        return false;
    }
    let base = c_api::native_base();
    ship.read::<Address>() == Some(image::address_in(base, space_suit::global::SPACESUIT_VTABLE.rva))
}

/// Slot 1 lost its ship without a death and has no controller, inside the window of its boarding.
fn aboard_due(k: u32, tick: u64, controller: Address) -> bool {
    let until = c_api::aboard_until();
    c_api::slot_lost(k) != 0
        && c_api::entry_dead(k) == 0
        && controller.is_null()
        && until != 0
        && tick <= until
}

/// A walking slot whose parked ship is another player's company's now (they gave it away) lets go of it in the first
/// pass behind the gift: from then on it is a walker without a ship, where it stands. What becomes of the ship is its
/// new owner's: its end takes nobody off a station into a spacesuit (`dying::lose`), and its guns are not leased to the
/// giver any more. Player 1 walks on at a loss as X4's own player does (`dying::lose`). Row: the event given:k.
fn given_turn(k: u32, slot: *mut PilotSlot) {
    if k < 2
        || c_api::entry_dead(k) != 0
        || c_api::slot_lost(k) != 0
        || c_api::slot_out(k) != 0
        || c_api::walking(k) == 0
    {
        return;
    }
    if c_api::given_ship(k, c_api::seat_ship(k)) == 0 || !dying::walks_on(k, slot) {
        return;
    }
    event(CText::of(c"given"), k);
}

/// A living slot's ship (or a shipless passenger's room) that is dying: death or loss. False: refused.
fn alive_turn(k: u32, tick: u64, slot: *mut PilotSlot, controller: Address) -> bool {
    if c_api::entry_dead(k) != 0 || c_api::slot_lost(k) != 0 {
        return true;
    }
    let room_dying = k >= 2
        && c_api::entry_resolved(k) == 0
        && c_api::seated(k) != 0
        && c_api::walking(k) != 0
        && c_api::seat_ship(k).is_null()
        && c_api::slot_ship_dying(k) != 0;
    if !dying::dying(slot) && !room_dying && !wreck::is_lost(k, slot) {
        return true;
    }
    if !wreck::gets_up(k) {
        return fail(c_api::foot_why());
    }
    if dying::off_seat(k, controller.as_c()) { dying::lose(k, tick) } else { dying::die(k, tick) }
}

/// A slot out in its suit whose ship was destroyed: no ship to return to (its home cleared); it stays where
/// it is.
fn home_gone(k: u32) {
    let home = c_api::air_home(k);
    if home != 0 && c_api::find_ship(home).is_null() {
        c_api::home_gone(k);
        event(CText::of(c"homegone"), k);
    }
}

/// Consume a scheduled spacesuit death (oxygen exhaustion / hull floor) or /respawn at its due tick.
fn suit_die_turn(k: u32, tick: u64) -> bool {
    let due = c_api::slot_suit_die_tick(k);
    if due == 0 || tick < due {
        return true;
    }
    let method = c_api::slot_suit_die_method(k);
    let fast = c_api::slot_suit_die_fast(k) != 0;
    c_api::suit_die_clear(k);
    if !dying::in_active_suit(k) {
        return true;
    }
    if method != 0 {
        let suit_id = c_api::slot_runtime(k);
        if suit_id != 0 {
            c_api::cause_set(k, tick, suit_id, 0, method);
            c_api::causes_noted_add();
        }
    }
    c_api::no_stay_set(k, 1);
    if !dying::die(k, tick) {
        return false;
    }
    if fast {
        if c_api::delay() != 0 {
            c_api::respawn_ticks(k, tick, tick.wrapping_add(dying::SEAT_LAG));
        }
        event(CText::of(c"respawn"), k);
    }
    true
}

/// Consume a pending U::Player kill/evacuation for slot `k` (from KillRecursive or GameOver guard) and
/// deterministically transition into the normal `pilot_death` respawn flow without ending the session.
fn player_killed_turn(k: u32, tick: u64) -> bool {
    let (killed, no_stay) = guard_install::take_player_killed(k);
    if !killed || c_api::entry_dead(k) != 0 {
        return true;
    }
    c_api::slot_lost_clear(k);
    if no_stay {
        c_api::no_stay_set(k, 1);
    }
    dying::die(k, tick)
}

/// A dead slot: its suit, then after the delay MD's new ship and the seat. With the stay bit slot 1 lives on
/// in X4's eject suit and slots 2..N in theirs (respawn::suit_pass): the delay's new ship is then never made,
/// unless `no_stay` is set (suit death or /respawn).
fn dead_turn(k: u32, tick: u64, controller: Address) -> Turn {
    let no_stay = c_api::slot_no_stay(k) != 0;
    if k == 1 && dying::stays() && !no_stay && !respawn::stay_first(tick, controller) {
        return Turn::Refused;
    }
    if c_api::entry_dead(k) == 0 {
        return Turn::Next;
    }
    if c_api::suit() != 0 && k >= 2 && !no_stay && !respawn::suit_pass(k, tick) {
        return Turn::Refused;
    }
    if c_api::delay() == 0 {
        return Turn::Next;
    }
    if no_stay || !dying::stays() {
        arrivals::comes_back(k); // a new ship is on its way
    }
    if c_api::slot_state(k) == DEAD
        && tick >= c_api::create_tick(k)
        && c_api::seat_tick(k) < c_api::window_stop()
    {
        if arrivals::is_to_wait(k) {
            let seats_in = c_api::seat_tick(k).wrapping_sub(c_api::create_tick(k));
            c_api::respawn_ticks(k, tick + 1, (tick + 1).wrapping_add(seats_in));
            return Turn::Next;
        }
        c_api::slot_state_set(k, CREATING);
        event(CText::of(c"create"), k);
    }
    if c_api::slot_state(k) == CREATING && tick >= c_api::seat_tick(k) {
        let ok = if k == 1 { respawn::arrive_first(tick, controller) } else { respawn::seat(k, controller) };
        if !ok {
            return Turn::Refused;
        }
    }
    Turn::Next
}
