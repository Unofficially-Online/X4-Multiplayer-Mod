//! X4 leaves the lock. Only its direct frame call may retry a busy section.
use x4::sync::X4Lock;
use x4::{Address, gate, image, os, thread};

use super::{c_api, event_guard, x4_needs};

/// Time allowed for retries after the first failed attempt.
pub const WAIT_MS: u64 = 250;

/// Acquire the section for X4 or account for the skipped half of the pass.
pub fn enter(section: Address, caller: Address) -> bool {
    c_api::count_call();
    let lock = X4Lock::at(section);
    if !gate::on_frame_thread() || !gate::active() {
        c_api::count_other();
        return lock.try_enter();
    }
    if lock.try_enter() {
        return true;
    }
    if caller != image::address(x4_needs::FRAME_RETURN) && !event_guard::in_frame_body_pass() {
        c_api::count_nested();
        return false;
    }
    c_api::count_wait();
    let start = os::tick_count64();
    while os::tick_count64().wrapping_sub(start) < WAIT_MS {
        thread::sleep(1);
        if lock.try_enter() {
            return true;
        }
    }
    c_api::count_loss();
    false
}
