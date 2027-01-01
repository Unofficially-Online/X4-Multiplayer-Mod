//! Drain both queues at a phase point. A timeout or an unreadable queue stops the gate.
use core::ffi::CStr;
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};

use x4::os::performance_counter;
use x4::thread::Handle;
use x4::{CText, Ordering};

use super::beside;
use super::c_api;
use super::long_waits;
use super::queue_read::read_queued;
use super::state::STATE;

/// Where the calculator is let run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Point {
    /// Before the path pass's release, at a step's head.
    Head = 0,
    /// Behind the path pass.
    BehindPass = 1,
    /// Between the probe's step and X4's job engine (`beside`).
    Window = 2,
}

/// The jobs run until `begin_beside` let the calculator go on.
static JOBS_BEFORE: AtomicI64 = AtomicI64::new(0);

/// A failure: the first failure stage is preserved, the failure counted (the next tick check stops the gate); false.
fn fail(why: &'static CStr) -> bool {
    if STATE.watch.failures.fetch_add(1, Ordering::SeqCst) == 0 {
        STATE.watch.stage.set(CText::of(why));
    }
    false
}

/// Route and steering jobs run since arming (interlocked reads).
pub(super) fn jobs_run() -> i64 {
    STATE.watch.calls.load(Ordering::SeqCst) + STATE.phase.steer_calls.load(Ordering::SeqCst)
}

/// The phase's event while it is on.
fn event() -> Option<Handle> {
    STATE.phase.event.get().filter(|_| c_api::phase_on() != 0)
}

/// The gate's phase point `point` (0 at the head, 1 behind the pass, any other one behind a pass whose routes may not
/// wait): true when both queues emptied (or nothing to do, or they wait for `beside`), false (stop) when a queue was
/// unreadable or the drain passed its bound.
pub fn apply_drain(point: u32) -> bool {
    match point {
        0 => beside::at_head() && drain(Point::Head),
        1 if event().is_some() && beside::leaves() => true,
        _ => drain(Point::BehindPass),
    }
}

/// Let the calculator run until both queues are empty, and wait for it.
pub(super) fn drain(point: Point) -> bool {
    let Some(event) = event() else {
        return true;
    };
    let Some(count) = read_queued() else {
        return fail(c"phase_queue");
    };
    if count == 0 {
        return true;
    }
    let jobs_before = jobs_run();
    let t0 = performance_counter();
    long_waits::opens();
    event.set();
    wait_until_empty(event, point, t0, jobs_before)
}

/// The calculator may run from now on while the frame thread goes on; false: there is nothing for it.
pub(super) fn begin_beside() -> bool {
    let Some(event) = event() else {
        return false;
    };
    match read_queued() {
        None => fail(c"phase_queue"),
        Some(0) => false,
        Some(_) => {
            JOBS_BEFORE.store(jobs_run(), Relaxed);
            long_waits::opens();
            event.set();
            true
        }
    }
}

/// What `begin_beside` let run is waited for, and the phase closed.
pub(super) fn end_beside() -> bool {
    let Some(event) = event() else {
        return true; // the gate's stop has opened the phase for good
    };
    wait_until_empty(event, Point::Window, performance_counter(), JOBS_BEFORE.load(Relaxed))
}

/// The frame thread waits since `t0` until both queues are empty; then the phase is closed and the wait counted.
fn wait_until_empty(event: Handle, point: Point, t0: i64, jobs_before: i64) -> bool {
    STATE.phase.drains.fetch_add(1, Ordering::SeqCst);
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
    long_waits::closes(point as u32, us);
    true
}
