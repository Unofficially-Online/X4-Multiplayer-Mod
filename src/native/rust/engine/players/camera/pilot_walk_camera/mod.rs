//! Walk camera: client k's camera hangs on its own walking or seated player's eye, not on slot 1's chain.
//! X4's camera keeps slot 1's chain of movement controllers (seat anchor, head, shakes); in the scope the chain
//! comes off, or starts after the head link, and goes back at the exit, where the finished shakes are aged out.
//! Turn on: native_gate_pilot_present_walk_camera and _seat_camera (both on by default).
//! Client k's own shakes stand there instead (`own_shake`).
//! Limits: presentation only, this client only.
//! History: docs/native/history/pilot_walk_camera.md
mod c_api;
mod chain_read;
mod chain_restore;
mod chain_set;
mod offset_hold;
pub mod own_shake;
mod pins_verify;
mod state;
mod status_write;
mod types;

use x4::{Address, Ordering};

use state::{EFFECTS_OFF, JOLTS, OWN_PUT, STATE};
use types::Chain;

/// Forgets the open scope and zeroes the counters and the ageing's stop (pwcam_reset, at pilot_present's arming).
pub fn reset() {
    OWN_PUT.set(false);
    STATE.open.set(false);
    STATE.foreign.set(false);
    STATE.hold_open.set(false);
    STATE.local.set(Address::new(0));
    STATE.holds.store(0, Ordering::Relaxed);
    STATE.hold_lost.store(0, Ordering::Relaxed);
    STATE.camera.set(Address::new(0));
    STATE.saved.set(Address::new(0));
    STATE.put.set(Address::new(0));
    for counter in [
        &STATE.scopes,
        &STATE.other,
        &STATE.lost,
        &STATE.seat_scopes,
        &STATE.seat_whole,
        &STATE.seat_shake,
        &STATE.long,
        &JOLTS,
        &EFFECTS_OFF,
    ] {
        counter.store(0, Ordering::Relaxed);
    }
    STATE.other_vtable.set(0);
    STATE.aged.store(0, Ordering::Relaxed);
    STATE.age_faults.store(0, Ordering::Relaxed);
    STATE.age_stopped.set(false);
}

/// In pres_enter (pwcam_enter).
fn enter(camera: Address, slot_walking: impl FnOnce() -> bool) {
    own_shake::age();
    chain_set::enter(camera, slot_walking);
}

/// Enter `pilot_walk_camera` on a SCOPE-serialized presentation helper thread.
pub(crate) fn helper_enter(camera: Address, walking: bool) {
    own_shake::age(); // X4 frees the links: not under the camera's lock
    crate::perf::camera_guard::locked(|| chain_set::enter(camera, || walking));
}

/// How this slot's own shakes move the eye in the scope being opened, for the HUD's place on a player on foot; None:
/// they do not stand on `camera` there.
pub(crate) fn own_movement(camera: Address) -> Option<own_shake::Pose> {
    let own = own_shake::head();
    if own.is_null() || !STATE.on.is_set() {
        return None;
    }
    let head = camera.offset(x4::data::camera::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if !head.is_null() && matches!(chain_read::seated_chain(head), Chain::Other { .. }) {
        return None;
    }
    own_shake::pose_from(own)
}

/// Player 1's own picture, every frame on his PC: in his seat it shakes as the others' (`own_shake::seat`); on foot
/// X4's chain moves it (the HEAD_OWN row's `own_shake=`, for the comparison with the other players').
pub(crate) fn look(camera: Address, player: Address) {
    own_shake::seat::arm_here();
    use x4::data::player as facts;
    let none = x4::image::read_global::<u32>(&facts::global::CONTROL_POSITION_NONE);
    if none.is_none() || player.offset(facts::CONTROL_POSITION).read::<u32>() != none {
        return;
    }
    crate::perf::camera_guard::locked(|| {
        let head = camera.offset(x4::data::camera::MOVEMENT_CONTROLLER).read::<Address>();
        own_shake::pose_from(head.unwrap_or(Address::NULL))
    });
}

/// Leave `pilot_walk_camera` on a helper thread via CAS restore (skipping frame-thread shake ageing).
pub(crate) fn helper_leave() {
    crate::perf::camera_guard::locked(chain_restore::leave_without_age);
}
