//! Wait for the builder to finish all work it can do. A synchronous join then holds builds closed.
use x4::{Address, os, thread};

use super::{c_api as c, requests_read, snapshots_capture};

/// Retry a previously deferred pop. The invalidated sets may have changed since the last join.
fn start(gate: bool) {
    c::set_joining(1);
    c::set_deferred(0);
    if gate {
        c::set_closed(0);
        if let Some(event) = c::open_event() {
            event.set();
        }
    }
}

/// Read the pending count and close the gate atomically with observing an idle builder.
fn idle(cache: Address, first: bool, gate: bool) -> Option<bool> {
    let Some(pending) = requests_read::pending(cache).filter(|&n| n >= 0) else {
        c::set_joining(0);
        return None;
    };
    if first {
        c::set_last_pending(pending as u64);
        if pending as u64 > c::max_pending() {
            c::set_max_pending(pending as u64);
        }
    }
    if c::busy() != 0 || if c::held() != 0 { c::deferred() == 0 } else { pending != 0 } {
        return Some(false);
    }
    if c::held() != 0 {
        c::add_held_deferred();
    }
    c::set_joining(0);
    if gate {
        c::set_closed(1);
        if let Some(event) = c::open_event() {
            event.reset();
        }
    }
    Some(true)
}

/// A successful drain reports elapsed microseconds. On failure the builder remains free to run.
pub fn drain(cache: Address, tick: u64, timeout: u32, gate: bool) -> Option<u64> {
    let begin = os::performance_counter();
    let frequency = os::performance_frequency();
    c::locked(|| start(gate));
    let mut passes = 0u64;
    loop {
        let Some((done, need_snap)) = c::locked(|| {
            idle(cache, passes == 0, gate)
                .map(|done| (done, !done && c::snapshot() != 0 && c::queued.get() > 0))
        }) else {
            c::fail(c"request_sets");
            return None;
        };
        if need_snap {
            snapshots_capture::capture(tick);
        }
        let elapsed = requests_read::micros(begin, os::performance_counter(), frequency);
        if done {
            c::add_passes(passes);
            return Some(elapsed);
        }
        if elapsed > u64::from(timeout) * 1000 {
            c::locked(|| c::set_joining(0));
            c::fail(c"join_timeout");
            return None;
        }
        thread::sleep(u32::from(passes >= 64));
        passes = passes.wrapping_add(1);
    }
}

/// Stop, failure or restore releases both kinds of waiter and makes cached results visible.
pub fn open() {
    if c::lock_ready() != 0 {
        c::locked(|| {
            c::set_closed(0);
            c::set_joining(0);
            if let Some(event) = c::open_event() {
                event.set();
            }
            c::hidden_count.set(0);
            if let Some(event) = c::snapshot_event() {
                event.set();
            }
        });
    }
}
