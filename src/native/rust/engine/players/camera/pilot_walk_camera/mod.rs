//! Walk camera: client k's camera hangs on its own walking or seated player's eye, not on slot 1's chain.
//! X4's camera keeps slot 1's chain of movement controllers (seat anchor, head, shakes); in the scope the chain
//! comes off, or starts after the head link, and goes back at the exit, where the finished shakes are aged out.
//! Turn on: native_gate_pilot_present_walk_camera and _seat_camera (both on by default).
//! Limits: presentation only, this client only; client k's own shots make no shake on its camera yet.
//! History: docs/native/history/pilot_walk_camera.md
mod c_api;
mod chain_read;
mod chain_restore;
mod chain_set;
mod offset_hold;
mod pins_verify;
mod state;
mod status_write;
mod types;

use x4::{Address, Ordering};

use state::STATE;

/// Forgets the open scope and zeroes the counters and the ageing's stop (pwcam_reset, at pilot_present's arming).
pub fn reset() {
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
    ] {
        counter.store(0, Ordering::Relaxed);
    }
    STATE.other_vtable.set(0);
    STATE.aged.store(0, Ordering::Relaxed);
    STATE.age_faults.store(0, Ordering::Relaxed);
    STATE.age_stopped.set(false);
}

/// Enter `pilot_walk_camera` on a SCOPE-serialized presentation helper thread.
pub(crate) fn helper_enter(camera: Address, walking: bool) {
    crate::perf::camera_guard::locked(|| chain_set::enter(camera, || walking));
}

/// Leave `pilot_walk_camera` on a helper thread via CAS restore (skipping frame-thread shake ageing).
pub(crate) fn helper_leave() {
    crate::perf::camera_guard::locked(chain_restore::leave_without_age);
}
