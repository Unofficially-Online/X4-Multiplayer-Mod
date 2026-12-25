//! X4 leaves the lock. Only its direct frame call may retry a busy section.
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};

use x4::sync::X4Lock;
use x4::{Address, gate, image, os, thread};

use super::{c_api, event_guard, x4_needs};

/// Time allowed for retries after the first failed attempt. A slow PC is waited for: how long decides nothing, unless
/// the section is never let go.
pub const WAIT_MS: u64 = 5000;

/// Halves left out before this session began: the counter runs as long as the game does.
static BEFORE: AtomicI64 = AtomicI64::new(0);

/// This PC left out half a pass in this session, so it is no longer in step with the others: the session ends
/// (perf/stations). The counter is the one of the half that is built in, C's or this one.
pub(crate) fn lost() -> bool {
    c_api::lost() > BEFORE.load(Relaxed)
}

/// A session begins: what was left out before it is no fault of it.
pub(crate) fn session_begins() {
    BEFORE.store(c_api::lost(), Relaxed);
}

/// Ask `take` until it has the section; false when `clock` (milliseconds) ran out first.
fn wait(mut take: impl FnMut() -> bool, clock: impl Fn() -> u64) -> bool {
    let start = clock();
    while clock().wrapping_sub(start) < WAIT_MS {
        if take() {
            return true;
        }
    }
    false
}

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
    let ask = || {
        thread::sleep(1);
        lock.try_enter()
    };
    if wait(ask, os::tick_count64) {
        return true;
    }
    c_api::count_loss();
    false
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::wait;

    /// A section let go after four seconds is waited for; one that is never let go is given up.
    #[test]
    fn a_slow_holder_is_waited_for() {
        let now = Cell::new(100u64);
        let clock = || {
            now.set(now.get() + 1);
            now.get()
        };
        assert!(wait(|| now.get() > 4_000, clock));
        assert!(!wait(|| false, clock));
    }
}
