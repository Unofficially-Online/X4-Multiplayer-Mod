//! Which ships a slot's clicks may not give orders to: another player's ship, or any ship a player holds a post
//! on (C's queue.h, the ship-slot rules of slots' orders). World state, the same on every client at a tick.
use x4::Address;

use super::c_api;
use super::state::STATE;
use super::types::PILOT_SLOTS;

/// The slot (1..N) whose ship the component of `runtime` is, 0 none (uirep_ship_slot). A ship its player gave to another
/// is not theirs any more, though they flew no other one since.
pub fn ship_slot(runtime: u64) -> u32 {
    let object = if runtime != 0 { c_api::component_of(runtime) } else { Address::NULL };
    let mut i = 0;
    while !object.is_null() && i < c_api::slot_count() && (i as usize) < PILOT_SLOTS {
        if c_api::slot_object(i) == object && c_api::ship_given(i + 1, object) == 0 {
            return i + 1;
        }
        i += 1;
    }
    0
}

/// The component of `runtime` is another slot's ship than `slot` (uirep_other_slot_ship).
pub fn other_slot_ship(runtime: u64, slot: u32) -> bool {
    let owner = ship_slot(runtime);
    owner != 0 && owner != slot
}

// Slot 1: X4's own player holds a control position; slots 2..N: seated and not walking, the ship whose post it
// took, else its seat's ship. NULL none; `None`: slot 1 with no canonical player yet.
/// The ship slot k's player holds a post on now, at its helm or another control post: X4's "player occupied
/// ship" (uirep_post_ship).
fn post_ship(k: u32) -> Option<Address> {
    if let Some(test) = STATE.orders.post_ship_test.get() {
        return Some(c_api::call_post_ship_test(test, k));
    }
    if k == 1 {
        if !c_api::p1_known() {
            return None;
        }
        return Some(if c_api::p1_seated() { c_api::p1_place_ship() } else { Address::NULL });
    }
    if k < 2 || k as usize > PILOT_SLOTS || !c_api::slot_seated(k) || c_api::slot_walking(k) {
        return Some(Address::NULL);
    }
    let aboard = c_api::slot_aboard(k);
    Some(if !aboard.is_null() { aboard } else { c_api::slot_ship(k) })
}

/// Slot k's player sits at a post in this ship now; slot 1 unknown: as if (uirep_sits_in).
pub fn sits_in(k: u32, object: Address) -> bool {
    post_ship(k).is_none_or(|ship| ship == object)
}

/// A player of any slot but `except` (0: of any slot) holds a post on this ship (uirep_ship_held). Slot 1
/// unknown: its own ship counts as held (the rule before).
fn ship_held_except(object: Address, except: u32) -> bool {
    let mut k = 1;
    while !object.is_null() && k <= c_api::slot_count() && k as usize <= PILOT_SLOTS {
        let held = k != except
            && match post_ship(k) {
                Some(ship) => ship == object,
                None => c_api::slot_object(k - 1) == object,
            };
        if held {
            return true;
        }
        k += 1;
    }
    false
}

/// A player of any slot holds a post on this ship (uirep_ship_held).
fn ship_held(object: Address) -> bool {
    ship_held_except(object, 0)
}

// Coop crew claims are refused by this rule alone: the ship a player flew earlier and left is the shared
// company's ship to crew for everyone.
/// Another player than slot `slot`'s holds a post on the component of `runtime` now: at its helm or another
/// control post (uirep_ship_held_other).
pub fn held_by_other(runtime: u64, slot: u32) -> bool {
    let object = if runtime != 0 { c_api::component_of(runtime) } else { Address::NULL };
    !object.is_null() && ship_held_except(object, slot)
}

/// A ship whose orders no click of slot `slot` may change: another player's ship, or any ship a player holds a
/// post on (uirep_slot_ship_for). A player's own ship it holds no post on is a fleet ship as X4 has it then.
pub fn slot_ship_for(runtime: u64, slot: u32) -> bool {
    let object = if runtime != 0 { c_api::component_of(runtime) } else { Address::NULL };
    if object.is_null() {
        return false;
    }
    let owner = ship_slot(runtime);
    (owner != 0 && owner != slot) || ship_held(object)
}

/// The component of `runtime` belongs to another player's company than slot `slot`'s: no order of theirs changes it
/// (uirep_friends_ship). X4 asks whose a ship is where it makes an order (CreateOrder3 answers 0), but not where it clears
/// a queue or ends a loop: its menus never offer that. A mod that looks after every ship it knows does call it, from
/// player 1's PC, for whom a friend's ship is a stranger's (Mimic Repeat Orders, 30 Dec: player 2's ship lost its orders).
/// Asked at the apply, so every client refuses alike.
pub fn friends_ship(runtime: u64, slot: u32) -> bool {
    let object = if runtime != 0 { c_api::component_of(runtime) } else { Address::NULL };
    !object.is_null() && c_api::friends_ship(slot, object) != 0
}
