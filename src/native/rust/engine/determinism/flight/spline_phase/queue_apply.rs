//! Drain both queues at a phase point. A timeout or an unreadable queue stops the gate.
use core::ffi::CStr;

use x4::os::performance_counter;
use x4::{CText, Ordering};

use super::c_api;
use super::long_waits;
use super::queue_read::read_queued;
use super::state::STATE;

/// A failure: the first failure stage is preserved, the failure counted (the next tick check stops the gate); false.
fn fail(why: &'static CStr) -> bool {
    if STATE.watch.failures.fetch_add(1, Ordering::SeqCst) == 0 {
        STATE.watch.stage.set(CText::of(why));
    }
    false
}

/// Route and steering jobs run since arming (interlocked reads).
fn jobs_run() -> i64 {
    STATE.watch.calls.load(Ordering::SeqCst) + STATE.phase.steer_calls.load(Ordering::SeqCst)
}

/// Drain at phase `point`: true when both queues emptied (or nothing to do), false (stop) when a queue was
/// unreadable or the drain passed its bound.
pub fn apply_drain(point: u32) -> bool {
    let Some(event) = STATE.phase.event.get().filter(|_| c_api::phase_on() != 0) else {
        return true;
    };
    let Some(count) = read_queued() else {
        return fail(c"phase_queue");
    };
    if count == 0 {
        return true;
    }
    let t0 = performance_counter();
    let jobs_before = jobs_run();
    STATE.phase.drains.fetch_add(1, Ordering::SeqCst);
    long_waits::opens();
    event.set();
    let start = x4::net::tick_count_ms() as u32;
    loop {
        let Some(count) = read_queued() else {
            event.reset();
            return fail(c"phase_queue");
        };
        if count == 0 {
            break;
        }
        if (x4::net::tick_count_ms() as u32).wrapping_sub(start) > STATE.phase.drain_ms.get() {
            event.reset();
            return fail(c"phase_drain_timeout");
        }
        c_api::switch_to_thread();
    }
    event.reset();
    let t1 = performance_counter();
    STATE.phase.jobs.fetch_add(jobs_run() - jobs_before, Ordering::SeqCst);
    let hz = STATE.qpc_hz.get();
    let us = if hz != 0 { (t1 - t0) * 1_000_000 / hz } else { 0 };
    if us > STATE.phase.max_us.load(Ordering::SeqCst) {
        STATE.phase.max_us.store(us, Ordering::SeqCst);
    }
    long_waits::closes(point, us);
    true
}
