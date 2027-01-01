//! The aim (Mindless slot 21, X4's player order at 0x7e8650) for a leased gun: the manual point from the slot's
//! record, or X4's own aim on the slot's target with the lead when the aim assist locks (the lock path
//! 0x7e8a42..0x7e8b6b); every aim folded into the receipt. Anything else is X4's own aim.
use x4::Address;
use x4::c::Opaque;

use super::assist_resolve::{assist_target, gun_target};
use super::c_api;
use super::cone_compute::cone;
use super::config_read::config;
use super::lock_resolve::lock_ok;
use super::receipt_encode::{edge_note, fold_note};
use super::record_read::{gun_at, record};
use super::ship_place_resolve;
use super::state::{STATE, bump_slot, count};
use super::types::{AimCall, LockState, STEER_ASSIST, STEER_MANUAL, path};
use crate::perf::sector_owner::aim_rows;

/// A controller as the handshake variables keep it (C's `void *`).
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// X4's lock path (paim_lock): the lock kept for slot 34, then X4's aim on the target (a10 = 0, the lead without
/// evasion) with slot 17 answering it; without the lock and a12: false, outputs untouched.
fn lock(slot: u32, index: u32, call: &AimCall, target: Address, gun: Address) -> u8 {
    let locked = config().is_some_and(|(_, min_distance)| lock_ok(target, gun, min_distance));
    let mut state = STATE.locks.at2(slot as usize - 1, index as usize);
    state.locked = u8::from(locked);
    STATE.locks.set_at2(slot as usize - 1, index as usize, state);
    if !locked {
        count(&STATE.counts.lock_refused);
    }
    if !locked && call.a12 == 0 {
        return 0;
    }
    STATE.target.set(opaque(target));
    STATE.target_for.set(opaque(call.controller));
    let result = c_api::original_aim(&AimCall { a10: 0, ..*call });
    STATE.target_for.set(Opaque::NULL);
    STATE.target.set(Opaque::NULL);
    count(if result != 0 { &STATE.counts.assisted } else { &STATE.counts.assist_missed });
    if result != 0 {
        bump_slot(&STATE.slot_locks, slot);
    }
    if index == 0 {
        let to = (result != 0).then(|| c_api::read_point(call.first));
        aim_rows::note(slot, gun, target, call.space, to);
    }
    result
}

/// An aim of ours answered true: Weapon::Move asks slot 18 next (0x8141ef), for the gimbal's turn (paim_turn).
fn turn(slot: u32, controller: Address, result: u8) -> u8 {
    if result != 0 {
        STATE.turn_for.set(opaque(controller));
        STATE.turn_target.set(opaque(gun_target(slot)));
    }
    result
}

/// Slot 21: the aim, in X4's order (paim_aim).
pub fn aim(call: &AimCall) -> u8 {
    count(&STATE.counts.calls);
    STATE.turn_for.set(Opaque::NULL);
    STATE.turn_target.set(Opaque::NULL);
    let found = if c_api::aim_armed() != 0 { gun_at(call.controller) } else { None };
    let Some((slot, index, gun)) = found.filter(|(_, _, gun)| !gun.is_null()) else {
        count(&STATE.counts.other);
        return c_api::original_aim(call);
    };
    if x4::os::thread_id() != c_api::ui_thread() {
        count(&STATE.counts.foreign);
        return c_api::original_aim(call);
    }
    // X4 clears its lock at each aim (a13).
    let fresh =
        LockState { controller: opaque(call.controller), tick: c_api::issued(), locked: 0, pad: [0; 7] };
    let (i, j) = (slot as usize - 1, index as usize);
    let kept = STATE.locks.at2(i, j);
    STATE.locks.set_at2(i, j, LockState { pad: kept.pad, ..fresh });
    let asked = if call.weapon.is_null() { gun } else { call.weapon };
    let ship = c_api::slot_object(slot - 1);
    let replayed = if call.first.is_null() || call.second.is_null() || call.space.is_null() || ship.is_null()
    {
        None
    } else {
        record(slot)
    };
    let Some((p, steer)) = replayed.filter(|(_, steer)| steer & (STEER_MANUAL | STEER_ASSIST) != 0) else {
        count(&STATE.counts.rest);
        fold_note(slot, index, path::REST, 0, None, 0.0);
        return c_api::original_aim(call);
    };
    // The aim assist without manual aim: the lock on a target in the gun's range.
    if steer & STEER_MANUAL == 0 {
        let target = assist_target(slot, gun, true);
        if target.is_null() {
            count(&STATE.counts.rest);
            fold_note(slot, index, path::REST, 1, None, 0.0);
            return c_api::original_aim(call);
        }
        let locked = lock(slot, index, call, target, asked);
        let out = (locked != 0).then(|| c_api::read_point(call.first));
        fold_note(slot, index, path::LOCK, u32::from(locked), out, 0.0);
        return turn(slot, call.controller, locked);
    }
    let t = ship_place_resolve::frame(slot, ship, ship, call.space);
    let applied = c_api::apply(&t, &p);
    let q = [applied[0], applied[1], applied[2], 0.0f32];
    if !q[0].is_finite() || !q[1].is_finite() || !q[2].is_finite() {
        count(&STATE.counts.rest);
        fold_note(slot, index, path::REST, 2, None, 0.0);
        return c_api::original_aim(call);
    }
    let point = [q[0], q[1], q[2]];
    let mut cosine = 0.0f32;
    // Manual aim with the aim assist: the lock while the point is in the cone.
    if steer & STEER_ASSIST != 0 {
        let target = assist_target(slot, gun, false);
        if !target.is_null()
            && let Some((cone_cosine, _)) = config()
        {
            let inside = cone(slot, &point, target, asked, call.space, cone_cosine, &mut cosine);
            edge_note(slot, index, cosine, cone_cosine);
            if inside {
                count(&STATE.counts.cone_hits);
                bump_slot(&STATE.slot_cones, slot);
                let locked = lock(slot, index, call, target, asked);
                let out = (locked != 0).then(|| c_api::read_point(call.first));
                fold_note(slot, index, path::CONE_HIT, u32::from(locked), out, cosine);
                return turn(slot, call.controller, locked);
            }
            count(&STATE.counts.cone_misses);
            // Outside the cone the angle steers nothing: the point below is the pilot's own. It stays out of the
            // fold, because the target's place comes from this client's own copy, which may be an old one.
            cosine = 0.0;
            count(&STATE.counts.no_angle);
        }
    }
    c_api::write_point(call.first, &q);
    c_api::write_point(call.second, &q);
    count(&STATE.counts.aimed);
    bump_slot(&STATE.slot_points, slot);
    let path = if steer & STEER_ASSIST != 0 { path::CONE_MISS } else { path::POINT };
    fold_note(slot, index, path, 1, Some(point), cosine);
    turn(slot, call.controller, 1)
}
