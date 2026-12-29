//! Process a suit request, a room arrival or a player already taken back by X4.
use x4::c::flag;
use x4::data::component;
use x4::{Address, CText};

use super::airlock_seat::{board, control_class, finish, location, release_body, release_seat, remove, seat};
use super::pins_verify::event;
use super::{airlock, c_api, suit_kit, suit_launch};

/// A dock action remains valid through the last tick of this window.
pub const DOCK_WINDOW: u64 = 900;

/// Resolve only identities the mission director has supplied.
fn find(id: u64) -> Address {
    if id == 0 { Address::NULL } else { c_api::air_find(id) }
}

/// Consume the scheduled request even if no suit arrived or the walk has already ended.
fn depart(k: u32, tick: u64) -> bool {
    if c_api::air_due(k) == 0 || tick < c_api::air_due(k) {
        return true;
    }
    let suit = find(c_api::air_suit(k));
    let thrown = airlock::thrown(k);
    c_api::air_due_clear(k);
    if suit.is_null() || !(airlock::walking(k) || (thrown && c_api::seated(k) != 0)) {
        c_api::air_cancel(k);
        if thrown {
            c_api::air_abandon(k);
            c_api::air_reset(k);
        }
        event(CText::of(c"noout"), k);
        return true;
    }
    let home = c_api::air_runtime(k);
    let ship = c_api::air_leaves(k); // the one it stands in, not always its own; read before the walk ends
    let (object, room) = location(k);
    c_api::air_lose(k);
    if !release_body(k) || !release_seat(k) {
        return false;
    }
    suit_kit::equip(k, suit);
    if !thrown {
        suit_launch::launch(k, suit, ship); // thrown out: no ship to start from, it stays where MD put it
    }
    if !seat(k, c_api::air_suit(k), CText::of(c"suited"), false) {
        return false;
    }
    // On a highway the ship is its traffic's now, as X4 has it; the suit has started where the ship was.
    if !thrown {
        c_api::air_ship_left(ship);
    }
    suit_launch::start(k, suit, tick);
    c_api::air_changed(k, object, room);
    c_api::air_control(k);
    c_api::air_outside(k, home);
    c_api::air_reset(k);
    c_api::air_clear_arrival(k);
    c_api::air_outs_add();
    true
}

/// Consume the room once. A failed ID read leaves the original home ID in place.
fn destination(k: u32, home: Address, to: &mut u64) -> (bool, Address) {
    if c_api::air_arrive(k) == 0 {
        return (false, Address::NULL);
    }
    let room = c_api::air_room(k);
    c_api::air_clear_arrival(k);
    if !home.is_null() && !room.is_null() && c_api::air_under(room, home) != 0 {
        return (true, Address::NULL);
    }
    if c_api::seated(k) != 0 {
        let aboard = airlock::aboard(k, room, home);
        if !aboard.is_null() {
            if let Some(id) = aboard.offset(component::RUNTIME_ID.offset).read() {
                *to = id;
            }
            return (false, aboard);
        }
    }
    if !room.is_null() {
        c_api::air_else_add();
    }
    (false, Address::NULL)
}

/// Read the parent even when the room alone confirms arrival.
fn home_ready(k: u32, suit: Address, home: Address, arrived: bool) -> bool {
    if home.is_null() || c_api::seated(k) == 0 || suit.is_null() {
        return false;
    }
    let Some(parent) = suit.offset(component::PARENT.offset).read() else {
        return false;
    };
    arrived || c_api::air_under(parent, home) != 0
}

/// An arrival may name the home ship or another ship the player can enter.
fn arrive(k: u32) -> bool {
    let home = find(c_api::air_home(k));
    let suit = c_api::air_ship(k);
    let mut to = c_api::air_home(k);
    let (arrived, aboard) = destination(k, home, &mut to);
    let other = !aboard.is_null();
    if other {
        if c_api::seated(k) == 0 || suit.is_null() {
            return true;
        }
    } else if !home_ready(k, suit, home, arrived) {
        return true;
    }
    let (object, room) = location(k);
    let class = control_class(suit);
    if !release_body(k) || !release_seat(k) {
        return false;
    }
    remove(suit);
    if !board(k, if other { aboard } else { home }, to, other) {
        return false;
    }
    finish(k, object, room, class);
    c_api::air_clear_arrival(k);
    if other {
        c_api::air_aboards_add();
    } else {
        c_api::air_homes_add();
    }
    true
}

/// A ship loss cancels its pending request. Death can have its own suit already scheduled.
pub fn pass(k: u32, tick: u64) -> i32 {
    if c_api::air_dead(k) != 0 || c_api::slot_lost(k) != 0 {
        let noted = airlock::thrown(k) && c_api::air_due(k) == u64::MAX;
        if noted || (c_api::slot_lost(k) != 0 && c_api::slot_out(k) == 1) {
            c_api::air_cancel_due(k);
        }
        c_api::air_abandon(k);
        c_api::air_reset(k);
        c_api::air_clear_arrival(k);
        return 1;
    }
    if c_api::slot_out(k) == 1 {
        if c_api::air_asked(k) == 1 {
            // The ship around it was shot down in the step before: MD's suit where that ship was.
            c_api::air_throw_due(k, tick.wrapping_add(c_api::air_lag()));
            event(CText::of(c"thrown"), k);
            return 1;
        }
        return flag(depart(k, tick));
    }
    if c_api::air_board_on() != 0 {
        c_api::air_clear_arrival(k);
        return c_api::air_board(k);
    }
    flag(arrive(k))
}

/// Test the dock deadline and confirm the live player is inside home, outside the suit.
fn taken_home(k: u32, tick: u64, suit: Address) -> bool {
    if c_api::slot_out(k) != 2
        || c_api::air_dead(k) != 0
        || c_api::slot_lost(k) != 0
        || c_api::air_dock_tick(k) == 0
        || tick > c_api::air_dock_tick(k).wrapping_add(DOCK_WINDOW)
        || c_api::seated(k) == 0
        || suit.is_null()
        || c_api::slot_player(k).is_null()
    {
        return false;
    }
    let home = find(c_api::air_home(k));
    if home.is_null()
        || home == suit
        || c_api::slot_player(k).offset(component::LIFECYCLE).read::<u8>() != Some(0)
    {
        return false;
    }
    let Some(inside) = c_api::slot_player(k).offset(component::PARENT.offset).read::<Address>() else {
        return false;
    };
    !inside.is_null() && c_api::air_under(inside, suit) == 0 && c_api::air_under(inside, home) != 0
}

/// Return zero for no dock, minus one for failure, or one after X4 has taken the player home.
pub fn taken(k: u32, tick: u64) -> i32 {
    let suit = c_api::air_ship(k);
    if !taken_home(k, tick, suit) {
        return 0;
    }
    let (object, room) = location(k);
    let class = control_class(suit);
    if !release_body(k) {
        return -1;
    }
    if suit.offset(component::LIFECYCLE).read::<u8>() == Some(0) && c_api::air_has_controller(k, suit) == 1 {
        if !release_seat(k) {
            return -1;
        }
        remove(suit);
    } else {
        c_api::air_retire(k);
    }
    if !seat(k, c_api::air_home(k), CText::of(c"home"), false) {
        return -1;
    }
    finish(k, object, room, class);
    c_api::air_homes_add();
    c_api::air_taken_add();
    1
}
