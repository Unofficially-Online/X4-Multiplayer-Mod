//! The preview hold: the Linear flight model's step consumes a pending move and stamps its start with the time
//! its caller supplies, so a local preview of it would take the move's start before the pathing pass. Its
//! vtable entry holds our step, which keeps such a call on the UI thread from running at all (C: nlh_step,
//! nlh_step_owned, nlh_step_arm, nlh_step_restore). A ship that is flown on through steps it missed is no preview: the
//! work between two steps runs in a phase of the UI, and says so (path_parallel/alone.rs).
use core::ffi::c_void;

use x4::data::linear_flight_control_model as linear;
use x4::facts::Function;
use x4::{Address, Ordering, gate, image, patch};

use super::c_api;
use super::phases_find::phase;
use super::state::STATE;
use super::types::{Scope, StepFn};
use crate::determinism::navigation::path_parallel::alone;

/// X4's Linear step, pinned whole (C's NLH_STEP / NLH_STEP_SIZE / NLH_STEP_SHA).
pub const STEP: &Function = &linear::proposed::function::STEP;
/// Bytes of the pinned step.
const STEP_BYTES: usize = STEP.size as usize;
/// The boot phase in which the session's frames are admitted.
const ADMITTED: i32 = 3;

/// The step's entry in the Linear model's vtable (C's X4P(NLH_STEP_SLOT)).
fn slot() -> Address {
    image::address(linear::proposed::site::VTABLE_STEP_ENTRY.rva)
}

/// A call on the UI thread in one of this client's own phases or an extra frame, while the hold is on in a
/// running session past its first tick; never replayed damage, another thread, loading or a stopped gate.
fn local_preview() -> bool {
    (gate::on_frame_thread() || crate::presentation::render::render_rng::on_slot_thread())
        && STATE.hold.on.load(Ordering::Relaxed) != 0
        && gate::active()
        && gate::boot_phase() == ADMITTED
        && gate::tick() != 0
        && !c_api::claims_damage_applying()
        && (c_api::render_frame_open() || phase() != Scope::NONE)
}

/// X4's Linear step of `model` (our entry): a local preview is held and counted; every other call runs X4's
/// step with the same arguments, also one of a ship that is flown on.
pub fn step(model: *mut c_void, pose: *const c_void, dt: f32, time: f64) {
    let hold = &STATE.step;
    if local_preview() && !alone::lets_step() {
        hold.held.set(hold.held.get() + 1);
        hold.tick.set(gate::tick());
        return;
    }
    let native = hold.native.get().expect("the Linear step the entry held");
    native(model, pose, dt, time);
}

/// Not installed, or the entry holds our step.
pub fn owned() -> bool {
    !STATE.step.installed.is_set() || slot().load_plain::<Address>() == c_api::step_entry()
}

/// After the hold's arming: the entry swapped to our step when `enabled`; again: whether it is still ours.
/// False: the entry or X4's step is not the pinned one, or the swap failed.
pub fn arm(enabled: bool) -> bool {
    let hold = &STATE.step;
    if hold.installed.is_set() {
        return owned();
    }
    if !enabled {
        return true;
    }
    let entry = STEP.entry();
    let mut body = [0u8; STEP_BYTES];
    if slot().load_plain::<Address>() != entry
        || !c_api::read_local(entry, &mut body)
        || !x4::mem::hash_ok(&body, STEP.sha())
    {
        return false;
    }
    hold.native.set(entry.as_c_fn::<StepFn>());
    hold.held.set(0);
    hold.tick.set(0);
    if !patch::swap_entry(slot(), entry, c_api::step_entry()) {
        return false;
    }
    hold.installed.set(true);
    true
}

/// At the stop: X4's step back while the entry holds ours; a foreign value stays.
pub fn restore() {
    let hold = &STATE.step;
    if !hold.installed.is_set() {
        return;
    }
    let native = hold.native.get().map_or(Address::NULL, |native| Address::new(native as usize));
    if patch::swap_entry(slot(), c_api::step_entry(), native) {
        hold.installed.set(false);
    }
}
