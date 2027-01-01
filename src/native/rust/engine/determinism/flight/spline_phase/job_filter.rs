//! Hold route and steering jobs until the main thread opens the phase, then time their execution.
use x4::os::performance_counter;
use x4::thread::sleep;
use x4::{Address, CText, Ordering, tls};

use crate::determinism::flight::dock_pause;

use super::c_api;
use super::job_count::count_job;
use super::long_waits;
use super::obstacle_order::{leave_out, sort_obstacles};
use super::state::STATE;
use super::types::{DELAY_MAX_MS, PHASE_HOLDS, WAIT_OBJECT_0};
use super::{ways, ways_kept};
use crate::perf::pipe_path::early;

/// native_gate_spline_calc_delay (test only): the worker sleeps at every job's entry, before the hold, as a worker
/// a busy PC keeps from its processor does.
pub fn wait_delay() {
    let ms = STATE.delay_ms.load(Ordering::SeqCst);
    if ms > 0 {
        STATE.delayed.fetch_add(1, Ordering::SeqCst);
        sleep(ms as u32);
    }
}

/// The phase is on and its event exists but is not set (the main thread is not draining).
fn phase_closed() -> bool {
    c_api::phase_on() != 0 && STATE.phase.event.get().is_some_and(|event| event.wait(0) != WAIT_OBJECT_0)
}

/// The phase is on and open: the gate's thread waits for this one, and nobody publishes a place meanwhile.
pub(super) fn phase_open() -> bool {
    c_api::phase_on() != 0 && STATE.phase.event.get().is_some_and(|event| event.wait(0) == WAIT_OBJECT_0)
}

/// `held_job`, then the thread's view word for the pass this job belongs to (X4MP_PATH_EARLY).
pub fn hold_job() {
    held_job();
    early::view_into(tls::x4_block());
}

/// Wait for the phase to open and count a timeout if the job has to run anyway. Another player's PC may stand, or this
/// step's pathing pass: a route worked out meanwhile would read another world than the other PCs' do. Before the first
/// step and behind the stop nobody opens the phase: one bound then.
fn held_job() {
    let Some(event) = STATE.phase.event.get() else {
        return;
    };
    if c_api::phase_on() == 0 || event.wait(0) == WAIT_OBJECT_0 {
        return;
    }
    STATE.phase.held.fetch_add(1, Ordering::SeqCst);
    let mut holds = 1;
    while event.wait(STATE.phase.hold_ms.get()) != WAIT_OBJECT_0 {
        if holds >= PHASE_HOLDS || c_api::stats_active() == 0 || c_api::stats_issued() == 0 {
            STATE.phase.timeouts.fetch_add(1, Ordering::SeqCst); // it runs, counted
            return;
        }
        holds += 1;
    }
}

/// The job's microseconds between two counter readings (0 before the install took the frequency).
pub(super) fn job_us(start: i64, end: i64) -> i64 {
    let hz = STATE.qpc_hz.get();
    if hz != 0 { (end - start) * 1_000_000 / hz } else { 0 }
}

/// Is the main thread executing a gated frame?
fn frame_open() -> bool {
    STATE.frame_open.load(Ordering::SeqCst) != 0
}

/// The route request's entry: delay, hold, obstacle canonicalization, X4's job (`run`), its time; X4's answer.
pub fn run_route(request: Address, run: impl FnOnce() -> u64) -> u64 {
    wait_delay();
    hold_job();
    sort_obstacles(request);
    let left_out = leave_out(request);
    let asks = long_waits::begins(request);
    let w = &STATE.watch;
    w.calls.fetch_add(1, Ordering::SeqCst);
    let open_in = frame_open();
    if open_in {
        w.in_frame_calls.fetch_add(1, Ordering::SeqCst);
    }
    let asked = ways::ask(request);
    let kept = ways_kept::ask(request);
    let start = performance_counter();
    let result = run();
    let end = performance_counter();
    let us = job_us(start, end);
    ways::note(asked, request);
    ways_kept::note(kept, request);
    count_job(0, us);
    long_waits::ends_way(asks, request, us);
    if let Some(left_out) = left_out {
        left_out.put_back();
    }
    result
}

/// The steering path job's entry (one worker; the job's own code runs unchanged): delay, hold, X4's job (`run`),
/// its time and row; whether the ship is to look for a way at all, `dock_pause` says.
pub fn run_steer(job: Address, run: impl FnOnce()) {
    wait_delay();
    if phase_closed() {
        STATE.phase.steer_held.fetch_add(1, Ordering::SeqCst);
    }
    hold_job();
    STATE.phase.steer_calls.fetch_add(1, Ordering::SeqCst);
    dock_pause::job_begins(job);
    let asks = long_waits::begins_dock();
    let start = performance_counter();
    run();
    let end = performance_counter();
    let us = job_us(start, end);
    dock_pause::job_ends(job);
    count_job(1, us);
    long_waits::ends_dock(asks, us);
}

/// Arm a repeatable test delay before each job. An invalid delay never installs a hook.
pub fn arm_delay(ms: f64) -> bool {
    if !(1.0..=f64::from(DELAY_MAX_MS)).contains(&ms) || ms != f64::from(x4::float::to_i32_c(ms)) {
        STATE.watch.stage.set(CText::of(c"delay"));
        return false;
    }
    let prior = STATE.delay_ms.load(Ordering::SeqCst);
    if prior != 0 {
        return prior == x4::float::to_i32_c(ms) && super::site_verify::owned();
    }
    if !super::hook_install::install() {
        return false;
    }
    STATE.delayed.store(0, Ordering::SeqCst);
    STATE.delay_ms.swap(x4::float::to_i32_c(ms), Ordering::SeqCst);
    true
}
