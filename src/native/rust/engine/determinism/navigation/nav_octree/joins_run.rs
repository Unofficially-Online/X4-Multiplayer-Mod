//! The main thread joins navigation after MoveWorker has parked and before the frame tick.
use x4::{Address, os};

use super::types::{DEADLINE, SYNC};
use super::{
    apart_track, builds_drain, c_api as c, inline_build, join_extras, join_wait, lookups_count,
    requests_read, results_publish, snapshots_capture,
};

/// The first deadline join drains everything requested before the first frame, without closing the gate.
fn deadline(cache: Address, build: Option<c::Build>, tick: u64, timeout: u32) -> bool {
    if c::drained() == 0 {
        let Some(elapsed) = builds_drain::drain(cache, tick, timeout, false) else {
            return false;
        };
        c::set_drain_us(elapsed);
        c::set_drained(1);
        c::set_drain_join(1);
    }
    let idle = c::locked(|| {
        let idle = c::live.get() == 0 || tick < c::next_due.get();
        if idle {
            c::set_visible_tick(tick);
        }
        idle
    });
    if idle {
        return true;
    }
    inline_build::deadline(cache, build, tick);
    c::locked(|| results_publish::deadline(tick));
    c::read_failures() == 0
}

/// Synchronize each mode, flushing the lookup frame first for modes that hide results.
fn synchronize(cache: Address, build: Option<c::Build>, tick: u64, timeout: u32) -> bool {
    if c::mode() == SYNC {
        return builds_drain::drain(cache, tick, timeout, true).is_some();
    }
    if c::mode() == DEADLINE {
        c::locked(|| lookups_count::flush(tick));
        return deadline(cache, build, tick, timeout);
    }
    if apart_track::on() {
        c::locked(|| {
            lookups_count::flush(tick);
            results_publish::apart(tick);
        });
        return c::read_failures() == 0;
    }
    if c::adapt_replay() != 0 || tick < c::replay_until() {
        c::locked(|| lookups_count::flush(tick));
        inline_build::replay(cache, build);
        return c::locked(|| results_publish::agreed(cache, tick)) && c::read_failures() == 0;
    }
    c::locked(|| {
        lookups_count::flush(tick);
        results_publish::agreed(cache, tick)
    }) && c::read_failures() == 0
}

/// The one-time deadline drain contributes to total time but never to the largest frame hitch.
fn record(elapsed: u64, observe: bool) {
    c::add_join();
    c::add_join_us(elapsed);
    if (observe || c::drain_join() == 0) && elapsed > c::max_join_us() {
        c::set_max_join_us(elapsed);
    }
    if !observe {
        c::set_drain_join(0);
    }
}

/// Capture before the first join's hold and before any inline build of a new request.
pub fn join_with(cache: Address, build: Option<c::Build>, tick: u64, timeout: u32) -> bool {
    if c::installed() == 0 || c::lock_ready() == 0 || (c::mode() < SYNC && c::snapshot() == 0) {
        return true;
    }
    if c::read_failures() != 0 {
        return false;
    }
    let start = os::performance_counter();
    snapshots_capture::capture(tick);
    if c::hold() != 0 {
        c::set_hold(0);
        join_wait::wait(cache, tick);
    }
    if c::sweep() != 0 {
        c::set_sweep(0);
        join_extras::take_out_here(cache);
    }
    let observe = c::mode() < SYNC;
    if observe && c::read_failures() != 0 {
        return false;
    }
    let ok = observe || synchronize(cache, build, tick, timeout);
    let end = os::performance_counter();
    let elapsed = requests_read::micros(start, end, os::performance_frequency());
    if ok {
        record(elapsed, observe);
    }
    ok
}

/// Read the live cache only for an installed join that actually has work to do.
pub fn join(tick: u64, timeout: u32) -> bool {
    if c::installed() == 0 || (c::mode() < SYNC && c::snapshot() == 0) {
        return true;
    }
    let Some(cache) = c::global_cache() else {
        c::fail(c"cache");
        return false;
    };
    join_with(cache, Some(c::native_build()), tick, timeout)
}
