//! A named draw (C's dclk_enter_call / dclk_leave_call): for the call the drawing thread's game time becomes the
//! frame's display time, then back.
use core::ffi::c_uint;

use x4::{Address, os};

use super::c_api;
use super::state::STATE;
use super::times_compute;
use super::types::SITES;

/// The thread's game time word and the value it held, when the draw at `site` was given the frame's time; None
/// when left as it is: off, not slot 10's drawing thread, or the time is not the frame's.
pub fn enter(site: c_uint) -> Option<(Address, f64)> {
    if STATE.mode.get() == 0 || site as usize >= SITES {
        return None;
    }
    STATE.calls.bump_at(site as usize);
    let owner = times_compute::owner_thread();
    let expected = if owner != 0 { owner } else { c_api::ui_thread() };
    let mine = os::thread_id() == expected || crate::perf::pipe_walk::helping();
    if STATE.frame.valid.get() == 0 || !mine || c_api::render_in_slot() == 0 {
        return None;
    }
    let now = c_api::thread_time_at();
    if now.is_null() || now.load_plain::<f64>() != STATE.frame.t.get() {
        // Another module moved the time for this call (the animation clock).
        return None;
    }
    let saved = now.load_plain::<f64>();
    now.store_plain::<f64>(STATE.frame.d.get());
    STATE.given.bump_at(site as usize);
    Some((now, saved))
}

/// The thread's game time back after the call (`slot` NULL: nothing).
pub fn leave(slot: Address, saved: f64) {
    if !slot.is_null() {
        slot.store_plain::<f64>(saved);
    }
}
