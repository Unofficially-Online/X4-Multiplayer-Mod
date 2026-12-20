//! Open the cache worker once per tick and close it as soon as this join's work has finished.
use x4::data::nav_mesh_cache;
use x4::{Address, image, os, thread};

use super::types::{
    ASYNC, BACKGROUND, DEFERRED, FORCED, IDLE, NATIVE, PARKED, RELEASE_MS, RELEASE_WAIT, SNAPSHOT,
};
use super::{c_api as c, cache_read, gather_pass, receipt_update, release_wait, timing, worker_gate};

/// A due background build with a nonzero delay consumes the extra stall allowance.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// The join can close the gate.
    Idle,
    /// More work remains within the ordinary timeout.
    Running,
    /// A background release is due and uses the extra stall allowance.
    Due,
}

/// Wait only until the sequence for which this ID was deferred has ended.
fn deferred() -> bool {
    c::deferred.get() != 0 && c::deferred_sequence.get() == c::join_sequence.get()
}

/// A busy object at the start of a build would need the next frame to clear it.
fn progress(cache: Address, tick: u64, pending: i64) -> Result<Progress, &'static core::ffi::CStr> {
    let starting = c::mode.get() != ASYNC || matches!(c::thread_state.get(), SNAPSHOT | NATIVE);
    if starting && c::busy_now.get() != 0 && c::held.get() != 0 && c::held_busy(cache) != 0 {
        return Err(c"build_busy");
    }
    let idle = if c::mode.get() != ASYNC || c::thread_state.get() == NATIVE {
        c::busy_now.get() == 0 && if c::held.get() != 0 { deferred() } else { pending == 0 }
    } else {
        match c::thread_state.get() {
            PARKED => pending == 0,
            DEFERRED => deferred(),
            BACKGROUND | RELEASE_WAIT => {
                if release_wait::effective() > tick {
                    true
                } else if c::thread_state.get() == BACKGROUND && c::delay.get() != 0 {
                    return Ok(Progress::Due);
                } else {
                    false
                }
            }
            _ => false,
        }
    };
    Ok(if idle { Progress::Idle } else { Progress::Running })
}

/// Publish the join under the lock. Returns `true` when already idle so the worker event stays closed.
fn open_or_idle(cache: Address, tick: u64, now: f64, start: i64) -> bool {
    worker_gate::close(FORCED);
    c::game_time.set(now);
    c::join_tick.set(tick);
    c::join_count.set(0);
    c::join_sequence.set(c::join_sequence.get().wrapping_add(1));
    c::set_join_opened(start);
    if c::closed.get() != 0
        && c::held.get() == 0
        && c::queue_state() == IDLE
        && let Some(0) = cache_read::pending(cache)
    {
        c::last_pending.set(0);
        if matches!(progress(cache, tick, 0), Ok(Progress::Idle)) {
            c::joining.set(0);
            return true;
        }
    }
    c::joining.set(1);
    c::closed.set(0);
    if let Some(event) = c::open_event() {
        event.set();
    }
    false
}

/// A successful idle check closes the gate. Error paths deliberately leave it open.
fn close() {
    if c::held.get() != 0 && c::deferred.get() != 0 {
        c::held_deferred.set(c::held_deferred.get().wrapping_add(1));
    }
    c::joining.set(0);
    c::closed.set(1);
    if let Some(event) = c::open_event() {
        event.reset();
    }
}

/// Keep the original counter sentinel and accumulate disjoint stall intervals.
#[derive(Default)]
struct Wait {
    /// Retries since this join opened.
    passes: u64,
    /// Counter at the start of a stall, zero between stalls.
    stall_start: i64,
    /// Accumulated microseconds from completed stalls.
    stall: u64,
    /// Whether a previous stall extended the timeout for this join.
    stalled: bool,
}

impl Wait {
    /// Sample the pending high-water mark once, before invoking the held busy callback.
    fn poll(&mut self, cache: Address, tick: u64) -> Result<Progress, &'static core::ffi::CStr> {
        let pending = cache_read::pending(cache).filter(|&n| n >= 0).ok_or(c"counts")?;
        if self.passes == 0 {
            c::last_pending.set(pending as u64);
            if pending as u64 > c::max_pending.get() {
                c::max_pending.set(pending as u64);
            }
        }
        let state = progress(cache, tick, pending)?;
        if state == Progress::Due && self.stall_start == 0 {
            self.stall_start = os::performance_counter();
        }
        if state != Progress::Due && self.stall_start != 0 {
            self.stall = self.stall.wrapping_add(timing::since(self.stall_start));
            self.stall_start = 0;
            self.stalled = true;
        }
        if state == Progress::Idle {
            close();
        }
        Ok(state)
    }

    /// Yield on the first 64 passes, then wait for a posted gather if the event exists.
    fn retry(&mut self) {
        let previous = self.passes;
        self.passes = previous.wrapping_add(1);
        if previous < 64 {
            thread::sleep(0);
        } else if let Some(wake) = c::wake() {
            wake.wait(1);
        } else {
            thread::sleep(1);
        }
    }

    /// Service callbacks outside the lock, and charge elapsed time even on the final idle pass.
    fn run(
        &mut self,
        cache: Address,
        tick: u64,
        start: i64,
        frequency: i64,
        timeout: u32,
    ) -> Result<u64, &'static core::ffi::CStr> {
        loop {
            gather_pass::serve();
            let state = c::locked(|| {
                let result = self.poll(cache, tick);
                if result.is_err() {
                    c::joining.set(0);
                }
                result
            })?;
            let elapsed = timing::micros(start, os::performance_counter(), frequency);
            if state == Progress::Idle {
                return Ok(elapsed);
            }
            let extra = if state == Progress::Due || self.stalled { RELEASE_MS } else { 0 };
            if elapsed > (u64::from(timeout) + extra) * 1000 {
                c::locked(|| c::joining.set(0));
                return Err(c"join_timeout");
            }
            self.retry();
        }
    }

    /// Charge stalls even if a failure prevents the join's receipt from being folded.
    fn finish(self, tick: u64, elapsed: u64) -> bool {
        if self.stalled {
            c::stalls.set(c::stalls.get().wrapping_add(1));
            c::stall_us.set(c::stall_us.get().wrapping_add(self.stall));
            if self.stall > c::max_stall_us.get() {
                c::max_stall_us.set(self.stall);
            }
        }
        if c::failure_count() != 0 {
            return false;
        }
        receipt_update::include_builds(tick);
        c::join_passes.set(c::join_passes.get().wrapping_add(self.passes));
        c::joins.set(c::joins.get().wrapping_add(1));
        c::join_us.set(c::join_us.get().wrapping_add(elapsed));
        if elapsed > c::max_join_us.get() {
            c::max_join_us.set(elapsed);
        }
        true
    }
}

/// Join a supplied cache, including a test cache with its own time and callbacks.
pub fn join_with(cache: Address, tick: u64, now: f64, timeout: u32) -> bool {
    if c::installed.get() == 0 || c::lock_ready() == 0 || !worker_gate::gated() {
        return true;
    }
    if c::failure_count() != 0 {
        return false;
    }
    let start = os::performance_counter();
    let frequency = os::performance_frequency();
    c::join_thread.set(os::thread_id());
    let mut wait = Wait::default();
    let result = if c::locked(|| open_or_idle(cache, tick, now, start)) {
        Ok(timing::micros(start, os::performance_counter(), frequency))
    } else {
        wait.run(cache, tick, start, frequency, timeout)
    };
    match result {
        Ok(elapsed) => wait.finish(tick, elapsed),
        Err(why) => {
            c::fail(why);
            false
        }
    }
}

/// The gate checks the guarded cache pointer before asking for the frame's TLS time.
pub fn join(tick: u64, timeout: u32) -> bool {
    if c::installed.get() == 0 || !worker_gate::gated() {
        return true;
    }
    let cell = image::address(nav_mesh_cache::global::INSTANCE.rva);
    let Some(cache) = cell.read::<Address>().filter(|p| !p.is_null()) else {
        c::fail(c"cache");
        return false;
    };
    let mut now = 0.0;
    if c::frame_time(&mut now) == 0 {
        c::fail(c"time");
        return false;
    }
    join_with(cache, tick, now, timeout)
}

/// Stop, failure and restore allow both takes and builds through the gate.
pub fn open_builds() {
    if c::lock_ready() != 0 {
        c::locked(|| {
            c::closed.set(0);
            c::joining.set(0);
            if let Some(event) = c::open_event() {
                event.set();
            }
        });
    }
}
