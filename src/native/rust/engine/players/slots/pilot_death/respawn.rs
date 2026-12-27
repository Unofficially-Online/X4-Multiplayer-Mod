//! Preserve held state and range releases across the first player's death, then seat the replacement.

use x4::data::{component, input::proposed, player_controller, space_suit};
use x4::{Address, CText, image};

use super::c_api::{self, StockEvent};
use super::pins_verify::{event, fail};
use super::vehicle1::{Arrival, arrival};
use super::{dying, suit_kit, x4_needs};

/// State and range use separate rows of the C input bank.
pub const STATE: u32 = 1;
/// The range row.
pub const RANGE: u32 = 2;
/// Input IDs below this have a place in the bank.
const INPUTS: u32 = 512;

/// Retain the original nonzero value test on the range's raw bits.
pub fn note(record: *const StockEvent) {
    let kind = c_api::held_kind(record);
    if matches!(kind, STATE | RANGE) {
        let id = c_api::held_id(record);
        if id < INPUTS {
            c_api::held_set(u32::from(kind == RANGE), id, u8::from(c_api::held_value(record) != 0));
        }
    }
}

/// Walk each held binding through the replay dispatcher only after all replay handlers for that ID are accepted.
pub fn release_held() -> bool {
    let map = c_api::flight_input().offset(proposed::MAPPING);
    for (row, kind) in [(0, STATE), (1, RANGE)] {
        let header = map.offset((proposed::ACTION_MAP_SIZE * kind) as usize);
        for id in 0..INPUTS {
            if c_api::held(row, id) == 0 {
                continue;
            }
            if c_api::held_handlers_ok(map, kind, id) == 0 {
                return false;
            }
            c_api::held_release(header, kind, id as i32);
            c_api::held_set(row, id, 0);
        }
    }
    true
}

/// Retire a vanished suit, or consume a scheduled suit exactly once on its due tick.
pub fn suit_pass(k: u32, tick: u64) -> bool {
    if c_api::slot_in_suit(k) != 0 {
        if c_api::seated(k) != 0 && c_api::find_ship(c_api::occupied_id(k)) != c_api::occupied_ship(k) {
            c_api::retire(k);
            c_api::suited_set(k, 0);
            event(CText::of(c"nosuit"), k);
        }
        return true;
    }
    if c_api::suit_tick(k) == 0 || tick < c_api::suit_tick(k) {
        return true;
    }
    c_api::suit_due_clear(k);
    if c_api::suit_id(k) == 0 {
        return fail(CText::of(c"suit_no_ship"));
    }
    let suit = c_api::find_ship(c_api::suit_id(k));
    if suit.is_null() {
        return fail(CText::of(c"suit_gone"));
    }
    suit_kit::equip(k, suit);
    if c_api::seat_suit(k, suit) == 0 {
        c_api::why_set(c_api::seat_why());
        return false;
    }
    c_api::suited_set(k, 1);
    event(CText::of(c"insuit"), k);
    if dying::stays() {
        return stay(k);
    }
    true
}

/// The stay of slot k (2..N): its seated suit is its vehicle now, as after its airlock (alive, out, no home,
/// MD's controls); a living slot has no scheduled respawn ticks.
fn stay(k: u32) -> bool {
    c_api::air_renew(k, c_api::suit_id(k));
    if c_api::air_resolve(k) == 0 {
        return fail(CText::of(c"stay_unresolved"));
    }
    c_api::dead_set(c_api::dead() & !(1 << (k - 1)));
    c_api::stay_live(k);
    c_api::stay_out(k);
    c_api::stay_home(k);
    c_api::stays_add(k);
    c_api::air_control(k);
    event(CText::of(c"stay"), k);
    true
}

/// The spacesuit X4's controller flies (X4's eject made it for its own player), if it flies one.
fn eject_suit(controller: Address) -> Option<Address> {
    if controller.is_null() {
        return None;
    }
    let suit = controller.offset(player_controller::proposed::CONTROLLED.offset).read::<Address>()?;
    let table = image::address_in(c_api::native_base(), space_suit::global::SPACESUIT_VTABLE.rva);
    (!suit.is_null() && suit.read::<Address>() == Some(table)).then_some(suit)
}

/// Ticks past SUIT_LAG that slot 1 waits for X4's own eject suit before it asks for one of its own.
pub const EJECT_WAIT: u64 = 10;

// X4 ejects its player only from the damage path; a death off it (a hull set to zero) left slot 1 without a suit
// until the delayed new ship. The probe hands `suit:1` to MD's Suit cue: the suit where the ship last flew, X4's
// player moved into it by X4's own teleport; stay_first then adopts it as it adopts the eject's.
/// Slot 1 asks for its own suit at the death spot once, after X4's eject had its ticks.
pub fn ask_due(tick: u64, dead_tick: u64, asked: bool, ejected: bool) -> bool {
    !asked && !ejected && tick >= dead_tick.wrapping_add(dying::SUIT_LAG + EJECT_WAIT)
}

// X4's eject suit, or the one slot 1 asked for (ask_due), becomes its vehicle through the respawn's own seat.
/// The stay of slot 1: its spacesuit is its vehicle (no new ship); without one it waits. False: refused.
pub fn stay_first(tick: u64, controller: Address) -> bool {
    if c_api::slot_state(1) != super::types::DEAD
        || tick < c_api::slot_dead_tick(1).wrapping_add(dying::SUIT_LAG)
    {
        return true;
    }
    let ejected = eject_suit(controller).is_some();
    if c_api::suit() != 0 && ask_due(tick, c_api::slot_dead_tick(1), c_api::suit_tick(1) != 0, ejected) {
        c_api::request_suit(1, tick);
        event(CText::of(c"suit"), 1);
    }
    let Some(suit) = eject_suit(controller) else {
        return true;
    };
    c_api::suit_due_clear(1);
    let Some(id) = suit.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|&id| id != 0) else {
        return true;
    };
    c_api::respawn_id_set(1, id);
    if !seat(1, controller) {
        return false;
    }
    c_api::vehicle_suit(1);
    c_api::stays_add(1);
    event(CText::of(c"stay"), 1);
    event(CText::of(c"suit1"), 1);
    true
}

/// Release body and seat before retiring the suit through its original virtual call.
/// Handles both waiting death suits (`in_suit != 0`) and `stay`-adopted / airlock suits (`out == 2`),
/// retiring cleanly instead of failing when the suit is already dead or detached.
fn leave_suit(k: u32) -> bool {
    let suit = c_api::occupied_ship(k);
    let live = !suit.is_null()
        && c_api::find_ship(c_api::occupied_id(k)) == suit
        && suit.offset(component::LIFECYCLE).read::<u8>() == Some(0);
    if !dying::release_body(k) {
        return false;
    }
    if c_api::seated(k) != 0 {
        if live && c_api::controller_present(k) == 1 {
            if !dying::release_seat(k) {
                return false;
            }
        } else {
            c_api::retire(k);
        }
    }
    c_api::suited_set(k, 0);
    c_api::air_returned(k);
    c_api::air_reset(k);
    c_api::air_clear_arrival(k);
    let mut now = 0.0;
    if live
        && c_api::death_time(&mut now) != 0
        && let Some(table) = suit.read::<Address>().filter(|p| !p.is_null())
    {
        x4_needs::remove_suit(suit, table, now);
    }
    true
}

/// Check the controller's back pointer before resetting the local flight switches.
fn first_seat(controller: Address) -> bool {
    let back = controller.offset(player_controller::proposed::CONTROLLED.offset);
    let invalid = || back.read::<Address>().is_none_or(|p| p != c_api::pilot_object(c_api::pilot(1)));
    if controller.is_null() || invalid() {
        c_api::first_control_lost();
        return fail(CText::of(c"respawn_not_in_control"));
    }
    c_api::first_control(controller);
    if !release_held() {
        return fail(CText::of(c"respawn_foreign_handler"));
    }
    true
}

/// Ticks past the seat's that slot 1 waits for X4's player to be in its new ship before the session stops.
pub const ARRIVE_WAIT: u64 = 1200;

// X4's teleport (0x7143c0) takes the helm for its player only where the ship's control room is a cockpit with a player's
// seat (S and M ships). On a big ship's bridge it puts them at the bridge's transporter, on foot, whatever is asked: until
// 26 Dec the session stopped there for everybody (163, respawn_not_in_control).
/// Slot 1 behind its new ship's teleport: seated, or on foot in it (its walk to the helm is its own); else it waits.
/// False: refused.
pub fn arrive_first(tick: u64, controller: Address) -> bool {
    let new = c_api::respawn_id(1);
    if new == 0 {
        return seat(1, controller); // no ship was made: named there
    }
    let seat_tick = c_api::seat_tick(1);
    match arrival(new, controller) {
        Arrival::Seated => seat(1, controller),
        Arrival::OnFoot => on_foot(tick, new),
        Arrival::NotYet if tick < seat_tick.wrapping_add(ARRIVE_WAIT) => {
            if tick == seat_tick {
                event(CText::of(c"wait"), 1);
            }
            true
        }
        Arrival::NotYet => seat(1, controller), // the stop's name
    }
}

// X4 turns the walking context on or off at the teleport, on player 1's own PC, and that edge is replayed some steps later:
// the slot is still dead then, and a dead slot's records are thrown away. So it is sent again, as the seat sends the flight
// control's edge. Without it a player on the new bridge cannot walk, and one who walked before sits with the walking keys on.
/// The walking context's edge once more, where the replayed state is not this client's own X4 player's.
fn walk_again() {
    let own = c_api::walk_local();
    if c_api::capturing() != 0
        && c_api::capture_slot() == 1
        && c_api::foot_armed() != 0
        && walk_lost(own, c_api::walk_replayed())
    {
        c_api::record_walk(u32::from(own != 0));
    }
}

/// `own` (-1: not known) is another state than the `replayed` one.
fn walk_lost(own: i32, replayed: i32) -> bool {
    own >= 0 && (own != 0) != (replayed != 0)
}

/// The new ship is slot 1's, its player walks in it: as after a stand-up.
fn on_foot(tick: u64, new: u64) -> bool {
    let slot = c_api::pilot(1);
    c_api::renew(slot, new);
    if c_api::resolve(slot) == 0 {
        c_api::resolve_failed(slot);
        return fail(CText::of(c"respawn_unresolved"));
    }
    c_api::uncontrolled(c_api::pilot_object(slot));
    c_api::flight_latch(); // the replayed flight state goes on from X4's, as after a seat
    if !release_held() {
        event(CText::of(c"held"), 1); // the rest is let go at the next seat behind a death; no reason to stop
    }
    c_api::walk_from(tick);
    c_api::suit_due_clear(1);
    c_api::vehicle_suit(0);
    walk_again();
    lives(1);
    event(CText::of(c"foot"), 1);
    true
}

/// Resolve and seat the new ship before recording the new life.
pub fn seat(k: u32, controller: Address) -> bool {
    let slot = c_api::pilot(k);
    if c_api::respawn_id(k) == 0 {
        return fail(CText::of(c"respawn_no_ship"));
    }
    if k >= 2 && (c_api::slot_in_suit(k) != 0 || c_api::slot_out(k) == 2) && !leave_suit(k) {
        return false;
    }
    c_api::renew(slot, c_api::respawn_id(k));
    if c_api::resolve(slot) == 0 {
        c_api::resolve_failed(slot);
        return fail(CText::of(c"respawn_unresolved"));
    }
    if k == 1 {
        if !first_seat(controller) {
            return false;
        }
    } else {
        c_api::frame_off(k);
        if c_api::seat(k) == 0 {
            c_api::why_set(c_api::seat_why());
            return false;
        }
    }
    if k == 1 {
        c_api::suit_due_clear(1); // its own suit's ask (stay_first): a living slot 1 waits for none
        c_api::vehicle_suit(0); // stay_first sets vehicle_suit(1) right after seat(1) when adopting a suit
        walk_again();
    }
    if c_api::capturing() != 0 && c_api::capture_slot() == k && c_api::local_active() == 1 {
        c_api::record_space();
    }
    lives(k);
    true
}

/// The new life's record.
fn lives(k: u32) {
    c_api::fire_clear(k);
    c_api::dead_set(c_api::dead() & !(1 << (k - 1)));
    c_api::no_stay_set(k, 0);
    c_api::suit_die_clear(k);
    c_api::mark_live(k);
    event(CText::of(c"live"), k);
}

#[cfg(test)]
mod tests {
    use super::dying::SUIT_LAG;
    use super::{EJECT_WAIT, ask_due, walk_lost};

    /// Both directions are sent again, an unknown state never.
    #[test]
    fn the_walking_edge_is_sent_where_it_was_lost() {
        assert!(walk_lost(1, 0) && walk_lost(0, 1));
        assert!(!walk_lost(1, 1) && !walk_lost(0, 0) && !walk_lost(-1, 0) && !walk_lost(-1, 1));
    }

    /// Slot 1 asks once, only after X4's eject had its ticks, and never when X4's eject suit is there.
    #[test]
    fn slot_one_asks_once_after_the_eject_wait() {
        let dead = 642;
        let due = dead + SUIT_LAG + EJECT_WAIT;
        assert!(!ask_due(due - 1, dead, false, false));
        assert!(ask_due(due, dead, false, false));
        assert!(ask_due(due + 300, dead, false, false));
        assert!(!ask_due(due, dead, true, false));
        assert!(!ask_due(due, dead, false, true));
    }
}
