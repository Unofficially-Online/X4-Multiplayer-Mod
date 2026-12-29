//! One pause per sample. The only work between suspend and resume is a context capture,
//! recording the current pass and a fault-guarded walk of the cached tables.
use core::sync::atomic::Ordering::Relaxed;

use x4::guard::{self, Filter};
use x4::thread::{self, Handle};
use x4::{Address, os};

use super::state::STATE;
use super::{c_api, counts_record, frames_walk, spikes_record, threads_follow};

/// A failed context read still contributes an empty sample after resumption.
#[derive(Default)]
struct Capture {
    /// Number of recorded frames.
    depth: usize,
    /// Reason for ending the walk.
    why: i32,
    /// Whether the chosen pass was running.
    step: bool,
    /// Pass start in performance counter ticks.
    started: u64,
}

/// Read the bounds and walk under the same exception handler. Do not acquire any locks here.
fn capture(target: Handle, busy: i32, now: u64, pcs: &mut [usize]) -> Capture {
    let parts = thread::CONTROL | thread::INTEGER | thread::FLOATING_POINT;
    let Some(mut context) = target.context(parts) else {
        counts_record::add(&STATE.totals.failed, 1);
        return Capture::default();
    };
    let mut started = c_api::simulation_start();
    let step = if busy < 0 { started != 0 } else { busy != 0 };
    if busy >= 0 {
        if !step {
            STATE.other_started.set(0);
        } else if STATE.other_started.get() == 0 {
            STATE.other_started.set(now);
        }
        started = STATE.other_started.get();
    }
    let mut why = 0;
    let depth = guard::catch(Filter::Any, || {
        let teb = STATE.teb.get();
        let lo = c_api::stack_limit(teb);
        let hi = c_api::stack_base(teb);
        frames_walk::walk(&mut context, lo, hi, pcs, &mut why)
    })
    .unwrap_or_else(|_| {
        counts_record::add(&STATE.totals.faults, 1);
        0
    });
    Capture { depth, why, step, started }
}

/// Measure pause time through the resume, then classify the sample and update the open window.
pub fn sample(busy: i32) {
    let start = os::performance_counter();
    let totals = &STATE.totals;
    // Without the lock the target may be halting all threads, this one, too: no sample then.
    let halting = thread::HaltLock::try_take();
    let Some(target) = STATE.target.get().filter(|h| halting.is_some() && h.suspend() != u32::MAX) else {
        counts_record::add(&totals.failed, 1);
        return;
    };
    STATE.pcs.with_mut(|pcs| {
        let result = capture(target, busy, start as u64, pcs);
        target.resume();
        drop(halting);
        let end = os::performance_counter();
        let frequency = os::performance_frequency();
        let elapsed = end.wrapping_sub(start).wrapping_mul(1_000_000);
        let us = elapsed.checked_div(frequency).unwrap_or(0) as u64;
        counts_record::add(&totals.pause_us, us);
        if us > totals.pause_max_us.load(Relaxed) {
            totals.pause_max_us.store(us, Relaxed);
        }
        let stack = &pcs[..result.depth];
        let (seen, inner) = counts_record::tally(stack, result.why, result.step);
        let depth = if STATE.spike_us.get() != 0 && result.step { spikes_record::encode(stack) } else { 0 };
        STATE.note_depth.set(depth);
        spikes_record::note(result.step, result.started, start as u64, seen, inner);
    });
}

/// Use a periodic high-resolution timer where available, falling back to a timed event wait.
fn timer(period: u32) -> Option<Handle> {
    let timer = thread::waitable_timer_create(true)?;
    if c_api::set_period(timer, period) {
        Some(timer)
    } else {
        timer.close();
        None
    }
}

/// Sample admitted steps until shutdown or a wait failure.
pub extern "system" fn run(_: Address) -> u32 {
    let timer = timer(STATE.period_ms.get());
    let stop = STATE.stop_event.get().expect("sampler stop event");
    loop {
        let result = match timer {
            Some(clock) => thread::wait_any(&[stop, clock], 1000),
            None => stop.wait(STATE.period_ms.get()),
        };
        if matches!(result, thread::WAIT_SIGNALLED | thread::WAIT_FAILED) {
            break;
        }
        if c_api::active_interlocked() == 0 || c_api::issued() == 0 {
            continue;
        }
        let Some((id, busy)) = threads_follow::target() else {
            continue;
        };
        if threads_follow::follow(id) {
            sample(busy);
        } else {
            counts_record::add(&STATE.totals.failed, 1);
        }
    }
    if let Some(clock) = timer {
        clock.close();
    }
    0
}
