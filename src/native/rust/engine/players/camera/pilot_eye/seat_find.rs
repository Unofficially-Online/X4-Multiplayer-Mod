//! The seat or the walk to present, found once per tick outside any scope (frame thread), and the vtable copy.
use core::ffi::CStr;

use x4::data::{component, container, player};
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, image};

use super::c_api::{self, Slot};
use super::pose_compose::{delta_from, identity, rigid};
use super::state::STATE;
use super::types::{Block, FPC_SLOTS, POSE_SLOT};

/// The seat's own target, where the ship has no UI anchor for that control position (an L or XL ship's bridge):
/// asked through the foot slots' lookup once they are armed; NULL without both answers (peye_seat_target).
pub fn seat_target(s: Slot) -> Address {
    if !c_api::foot_slots_armed() {
        return Address::NULL; // its functions are X4's once the foot slots are armed
    }
    let out = c_api::seat_lookup(s);
    if !out[0].is_null() && !out[1].is_null() { out[0] } else { Address::NULL }
}

/// The stage and the answer; off also drops D, the seat mode and the walker (peye_set).
fn set(stage: &'static CStr, on: bool) -> bool {
    STATE.stage.set(CText::of(stage));
    STATE.on.set(on);
    if !on {
        STATE.delta.set(identity());
        STATE.seat_mode.set(false);
        STATE.walk_fpc.set(Address::NULL);
    }
    on
}

/// Slot k's control position, read guarded; None when unreadable.
fn position_of(player_object: Address) -> Option<i32> {
    player_object.offset(player::CONTROL_POSITION).read::<i32>()
}

/// A component's parent, read guarded; None when unreadable or NULL.
fn parent_of(object: Address) -> Option<Address> {
    object.offset(component::PARENT.offset).read::<Address>().filter(|parent| !parent.is_null())
}

/// Slot 1 on foot (or the product's own seat): slot k's seat alone, the simulation's RNG word held
/// (peye_update_seat).
fn update_seat(s: Slot, room1: Address) -> bool {
    let Some(posk) = position_of(s.player()) else {
        return set(c"skip:position", false);
    };
    STATE.key.set([Address::NULL; 4]);
    let mut word = 0u64;
    let rng = c_api::rng_hold(&mut word);
    let mut b = Block(identity());
    let mut found = 0u8;
    let caught = guard::catch(Filter::AccessViolation, || {
        found = c_api::seat_call(s.ship(), &mut b, s.room(), &posk);
        if found == 0 && c_api::target_of_set() {
            // the seat's own target (seat_target)
            let target = c_api::target_of_call(s);
            if !target.is_null() && target != s.ship() {
                b = Block(identity());
                found = c_api::seat_call(target, &mut b, s.room(), &posk);
                if found != 0 {
                    STATE.target_seats.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
    });
    c_api::rng_back(rng, word);
    if caught.is_err() {
        return set(c"skip:fault", false);
    }
    if found == 0 {
        return set(c"skip:no_seat", false);
    }
    if !rigid(&b.0) {
        return set(c"skip:not_rigid", false);
    }
    STATE.seat_pose.set(b.0);
    STATE.seat_mode.set(true);
    STATE.delta.set(identity());
    STATE.key.set([c_api::canonical_ship(), room1, s.ship(), s.room()]);
    set(c"seat", true)
}

/// The vtable copy, built once from the stock vtable (read only, the same for the whole process): the column
/// object, the slots, our pose in the pose slot (peye_prepare).
fn prepare() {
    let stock = c_api::stock();
    if STATE.vt_ready.is_set() || stock.is_null() {
        return;
    }
    let mut vt = STATE.vt.get();
    vt[0] = c_api::slot_word(Address::new(stock.value() - 8));
    for i in 0..FPC_SLOTS {
        vt[1 + i] = c_api::slot_word(stock.offset(8 * i));
    }
    vt[1 + POSE_SLOT] = c_api::pose_hook();
    STATE.vt.set(vt);
    STATE.vt_ready.set(true);
}

/// Slot k walking: its own first-person controller's pose, keyed by both ships and rooms (part of peye_update).
fn update_walk(s: Slot, walker: Address, p1: Address, ship1: Address) -> bool {
    if !s.seated() || s.at().is_null() || p1.is_null() {
        return set(c"skip:parent", false);
    }
    let Some(room1) = parent_of(p1) else {
        return set(c"skip:parent", false);
    };
    STATE.delta.set(identity());
    STATE.key.set([ship1, room1, s.ship(), s.at()]);
    STATE.walk_fpc.set(walker);
    set(c"walk", true)
}

/// D for this tick (frame thread, no scope open: the canonical player as the simulation has it); taken every
/// tick: a seat is static, but a slot's ship may be a new one after a death (peye_update).
pub fn update(s: Slot) -> bool {
    let p1 = c_api::canonical_player();
    let ship1 = c_api::canonical_ship();
    STATE.updates.fetch_add(1, Ordering::SeqCst);
    STATE.seat_mode.set(false);
    STATE.walk_fpc.set(Address::NULL);
    if !c_api::seat_set() || c_api::stock().is_null() || !c_api::fpc_pose_set() {
        return set(c"off:functions", false);
    }
    prepare();
    let walker = c_api::walking_fpc(); // slot k on foot: its own FPC's pose
    if !walker.is_null() {
        return update_walk(s, walker, p1, ship1);
    }
    if STATE.own_seat.is_set() {
        if !s.seated() || s.ship().is_null() || s.room().is_null() || s.player().is_null() || p1.is_null() {
            return set(c"skip:parent", false);
        }
        let Some(room1) = parent_of(p1) else {
            return set(c"skip:parent", false);
        };
        return update_seat(s, room1);
    }
    update_delta(s, p1, ship1)
}

/// The D pose (only the tests: peye_own_seat 0): slot k's seat after slot 1's, or slot k's seat alone where
/// slot 1 is not seated in its own cockpit (the rest of peye_update).
fn update_delta(s: Slot, p1: Address, ship1: Address) -> bool {
    if !s.seated() || s.ship().is_null() || s.room().is_null() || s.player().is_null() || p1.is_null() {
        return set(c"skip:parent", false);
    }
    if ship1.is_null() {
        return set(c"skip:parent", false);
    }
    let Some(room1) = parent_of(p1) else {
        return set(c"skip:parent", false);
    };
    let cockpit = ship1.offset(container::ROOM).read::<Address>().unwrap_or(Address::NULL);
    if room1 != ship1 && room1 != cockpit {
        return if c_api::foot_armed() { update_seat(s, room1) } else { set(c"skip:slot1_seat", false) };
    }
    let Some(pos1) = position_of(p1) else {
        return set(c"skip:position", false);
    };
    let Some(posk) = position_of(s.player()) else {
        return set(c"skip:position", false);
    };
    // Slot 1 standing in its own cockpit has no control position: slot k's seat alone.
    let base = c_api::pnat_base();
    if c_api::foot_armed() && !base.is_null() {
        let none = image::address_in(base, player::global::CONTROL_POSITION_NONE.rva).read::<i32>();
        if none == Some(pos1) {
            return update_seat(s, room1);
        }
    }
    seats_both(s, ship1, room1, pos1, posk)
}

/// Both seats under one guard, the RNG word held, then D and its key (the end of peye_update).
fn seats_both(s: Slot, ship1: Address, room1: Address, pos1: i32, posk: i32) -> bool {
    STATE.key.set([Address::NULL; 4]);
    let mut word = 0u64;
    let rng = c_api::rng_hold(&mut word);
    let mut found1 = 0u8;
    let mut foundk = 0u8;
    let mut a = Block(identity());
    let mut b = Block(identity());
    let caught = guard::catch(Filter::AccessViolation, || {
        found1 = c_api::seat_call(ship1, &mut a, room1, &pos1);
        foundk = c_api::seat_call(s.ship(), &mut b, s.room(), &posk);
    });
    c_api::rng_back(rng, word);
    if caught.is_err() {
        return set(c"skip:fault", false);
    }
    if found1 == 0 || foundk == 0 {
        return set(c"skip:no_seat", false);
    }
    if !rigid(&a.0) || !rigid(&b.0) {
        return set(c"skip:not_rigid", false);
    }
    let mut d = [0.0f32; 16];
    let moves = delta_from(&a.0, &b.0, &mut d);
    STATE.delta.set(d);
    STATE.key.set([ship1, room1, s.ship(), s.room()]);
    set(if moves { c"on" } else { c"same" }, moves)
}
