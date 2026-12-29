//! A body into its seat's room and off it again by X4's own connect, in the slot's scope; a parked body's
//! attention; which seats have bodies.
use x4::c::void;
use x4::data::{component, player, universe};
use x4::guard::{Filter, catch};
use x4::{Address, CText, Ordering};

use super::state::STATE;
use super::types::DeliveryFn;
use super::{c_api, fail, fail_text, in_room, parent_of};

/// The universe's two camera words (active camera, then player camera), read as C reads them: one 16-byte read.
fn universe_cameras(universe: Address) -> Option<[usize; 2]> {
    let mut cameras = [0usize; 2];
    universe.offset(universe::proposed::ACTIVE_CAMERA).read_slice(&mut cameras).then_some(cameras)
}

/// X4's connect for `player` into `target` (NULL: off its parent), held and with the stand-in camera (pfbody_call).
/// Answers NULL or the why X4 did it anyway; `fault` on an access violation in X4's connect.
pub fn call(player: Address, target: Address, fault: &mut bool) -> CText {
    guarded(player, target, fault, None)
}

/// `player` off the tree while its seat goes on: the ship it leaves keeps its player, so X4's call that gives a ship
/// on a highway to the traffic is left out (pfbody_park_call).
pub fn park_call(player: Address, fault: &mut bool) -> CText {
    c_api::highway_park(1);
    let why = call(player, Address::NULL, fault);
    c_api::highway_park(0);
    why
}

/// `call`, or with `deliver` (and its context) an event that calls ConnectTo itself, delivered with the same
/// protection for its whole delivery in place of X4's connect (pfbody_guarded).
pub fn guarded(
    player: Address,
    target: Address,
    fault: &mut bool,
    deliver: Option<(DeliveryFn, *mut void)>,
) -> CText {
    let base = c_api::image_base();
    let universe =
        x4::image::address_in(base, universe::global::INSTANCE.rva).read::<usize>().map(Address::new);
    let Some(universe) = universe.filter(|universe| !universe.is_null()) else {
        return CText::of(c"body_universe");
    };
    let Some(cameras) = universe_cameras(universe) else { return CText::of(c"body_universe") };
    let camera = match player.offset(player::CAMERA).read::<usize>() {
        Some(camera) if camera == 0 || target.is_null() => camera,
        _ => return CText::of(c"body_camera"),
    };
    let hold = match player.offset(component::HOLD_COUNT).read::<i32>() {
        Some(hold) if hold >= 0 && hold != i32::MAX => hold,
        _ => return CText::of(c"body_hold"),
    };
    if player.offset(component::LIFECYCLE).read::<u8>().is_none_or(|life| life != 0) {
        return CText::of(c"body_killed"); // already dying: nothing to move
    }
    player.offset(component::HOLD_COUNT).store_plain(hold + 1);
    if camera == 0 {
        player.offset(player::CAMERA).store_plain(c_api::no_camera_address().value());
    }
    if !target.is_null() || deliver.is_some() {
        c_api::player_made(); // X4 tells the scripts of a player made: nobody was
    }
    // No connect set: C calls through NULL inside its guard, which catches it as an access violation.
    let connected = catch(Filter::AccessViolation, || match deliver {
        Some((deliver, context)) => {
            deliver(player.as_c().cast(), context);
            true
        }
        None => c_api::connect(player, target),
    });
    if !connected.unwrap_or(false) {
        *fault = true;
    }
    STATE.held.fetch_add(1, Ordering::SeqCst);
    let mut why = CText::NULL;
    // Our hold off again by a write (X4 kills an unheld parentless component), the stand-in out.
    let held = player.offset(component::HOLD_COUNT).read::<i32>();
    if held != Some(hold + 1) {
        why = CText::of(c"body_hold");
    }
    let held = held.unwrap_or(-1);
    player.offset(component::HOLD_COUNT).store_plain(if held > 0 { held - 1 } else { 0 });
    let kept = if camera != 0 { camera } else { c_api::no_camera_address().value() };
    if player.offset(player::CAMERA).read::<usize>() != Some(kept) {
        why = CText::of(c"body_camera"); // X4's camera stays
    } else if camera == 0 {
        player.offset(player::CAMERA).store_plain(0usize);
    }
    if STATE.no_camera.load().iter().any(|&byte| byte != 0) {
        why = CText::of(c"body_camera");
        STATE.no_camera.fill(0);
    }
    if universe_cameras(universe) != Some(cameras) {
        why = CText::of(c"body_camera");
    }
    if player.offset(component::LIFECYCLE).read::<u8>().is_none_or(|life| life != 0) {
        why = CText::of(c"body_killed"); // X4 kills it: the game over follows
    }
    why
}

/// The parent of a slot's player, 1 when it cannot be read (pfbody_parent).
pub fn parent(player: Address) -> Address {
    parent_of(player)
}

/// P_k into its seat's room, in its scope (pfbody_connect_slot).
pub fn connect_slot(k: u32) -> bool {
    if c_api::slot_seated(k) == 0
        || c_api::slot_roomless(k) != 0
        || c_api::slot_room(k).is_null()
        || c_api::slot_player(k).is_null()
    {
        return fail(c"body_seat");
    }
    if parent_of(c_api::slot_player(k)) != c_api::slot_room(k) {
        return fail(c"body_parent");
    }
    if c_api::slot_enter(k) == 0 {
        return fail(c"body_scope");
    }
    // The seat's upward pointer off: ConnectTo takes it out of no list.
    c_api::slot_player(k).offset(component::PARENT.offset).store_plain(0usize);
    let mut fault = false;
    let mut why = call(c_api::slot_player(k), c_api::slot_room(k), &mut fault);
    let parent = parent_of(c_api::slot_player(k));
    if fault || !why.is_null() || parent != c_api::slot_room(k) {
        // Not at the seat as asked: off again, the upward pointer back, then stop.
        if !fault && !parent.is_null() {
            let off = call(c_api::slot_player(k), Address::NULL, &mut fault);
            if why.is_null() {
                why = off;
            }
        }
        c_api::slot_player(k).offset(component::PARENT.offset).store_plain(c_api::slot_room(k).value());
    }
    let left = c_api::slot_leave(k);
    if fault {
        return fail(c"body_connect_fault");
    }
    if !why.is_null() {
        return fail_text(why);
    }
    if parent != c_api::slot_room(k) {
        return fail(c"body_connect");
    }
    if left == 0 {
        return fail(c"body_leave");
    }
    STATE.mask.set(STATE.mask.get() | super::types::slot_bit(k));
    STATE.connects.fetch_add(1, Ordering::SeqCst);
    true
}

/// In slot k's scope right after a park, the upward pointer back: X4's attention routine on P_k, so a parked
/// player keeps the level its seat's room gives it (pfbody_park_attention).
fn park_attention(player: Address, level_in: i32) {
    let parked = player.offset(component::ATTENTION.offset).read::<i32>().unwrap_or(-1);
    STATE.park_levels.set_at(0, level_in);
    STATE.park_levels.set_at(1, parked);
    STATE.park_levels.set_at(2, parked);
    if STATE.attention.get().is_none() {
        return;
    }
    if catch(Filter::AccessViolation, || c_api::attention(player)).is_err() {
        c_api::async_fail(CText::of(c"body_attention_fault"));
        return;
    }
    let after = player.offset(component::ATTENTION.offset).read::<i32>().unwrap_or(-1);
    STATE.park_levels.set_at(2, after);
    STATE.park_attentions.fetch_add(1, Ordering::SeqCst);
}

/// P_k off its room again, in its scope; the seat's upward pointer back. `place`: the seat goes on (a park),
/// so P_k keeps its room's mark and attention (pfbody_disconnect_slot_as).
pub fn disconnect_slot_as(k: u32, place: bool) -> bool {
    if !in_room(k) {
        return true;
    }
    if c_api::slot_enter(k) == 0 {
        return fail(c"body_scope");
    }
    let level_in = c_api::slot_player(k).offset(component::ATTENTION.offset).read::<i32>().unwrap_or(-1);
    let mut fault = false;
    let why = if place {
        park_call(c_api::slot_player(k), &mut fault)
    } else {
        call(c_api::slot_player(k), Address::NULL, &mut fault)
    };
    let parent = parent_of(c_api::slot_player(k));
    if !fault && parent.is_null() {
        c_api::slot_player(k).offset(component::PARENT.offset).store_plain(c_api::slot_room(k).value());
        STATE.mask.set(STATE.mask.get() & !super::types::slot_bit(k));
        STATE.disconnects.fetch_add(1, Ordering::SeqCst);
        if place && why.is_null() {
            park_in(c_api::slot_player(k), c_api::slot_room(k), level_in);
        }
    }
    let left = c_api::slot_leave(k);
    if fault {
        return fail(c"body_disconnect_fault");
    }
    if !why.is_null() {
        return fail_text(why);
    }
    if !parent.is_null() {
        return fail(c"body_disconnect");
    }
    left != 0 || fail(c"body_leave")
}

/// A parked `player` (its upward pointer to `room`): the mark of that room when it is placed, then the attention
/// it has in its seat (pfbody_park_in).
pub fn park_in(player: Address, room: Address, level_in: i32) {
    if STATE.mark.get().is_some() && room_in_universe(room) {
        c_api::mark(player, 1);
        STATE.marks.fetch_add(1, Ordering::SeqCst);
    }
    park_attention(player, level_in);
}

/// Whether a room is set and in the universe (C's `s->room && read_local(s->room + PLACED) && in`).
fn room_in_universe(room: Address) -> bool {
    !room.is_null() && room.offset(component::IN_UNIVERSE.offset).read::<u8>().is_some_and(|byte| byte != 0)
}

/// Off its room for good: the seat ends, or the session stops (pfbody_disconnect_slot).
pub fn disconnect_slot(k: u32) -> bool {
    disconnect_slot_as(k, false)
}

/// A seat a body sits at: slot k alive and seated in its own ship's cockpit room, not walking (pfbody_seat_ok).
pub fn seat_ok(k: u32) -> bool {
    if c_api::start_is_foot(k) != 0 {
        return false; // about to stand where it was saved (players/slots/pilot_start.h)
    }
    (c_api::slot_mask() >> (k - 1) & 1 != 0)
        && c_api::slot_seated(k) != 0
        && c_api::slot_walking(k) == 0
        && c_api::slot_aboard(k).is_null()
        && c_api::slot_roomless(k) == 0
        && !c_api::slot_room(k).is_null()
        && !c_api::slot_player(k).is_null()
        && c_api::slot_dead(k) == 0
}

/// Before slot k's seat ends: the body off its room, where the kill guard could not take it (pfbody_release_slot).
pub fn release_slot(k: u32) -> bool {
    if !STATE.armed.is_set() || !(2..=super::types::LAST_SLOT).contains(&k) || !in_room(k) {
        return true;
    }
    if !disconnect_slot(k) {
        return false;
    }
    STATE.kill_late.fetch_add(1, Ordering::SeqCst);
    true
}
