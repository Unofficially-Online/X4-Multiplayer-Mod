//! The main-thread frame boundary and the short wait made on the RegionManager thread. X4MP_TRAFFIC_NOWAIT
//! (default 1; releases 1e842f988, 9ba4c85d2): 1 joins the region pass at the frame join and leaves the
//! traffic pass's join to the end of the next step's path release (late_finish), while keeping the session's
//! pass stride active; 2 runs with the synchronous wait; 0 turns nowait off.
use x4::{gate, net, os, thread};

use super::types::{AFTER, BEFORE, RECORD_US, STRIDE_MAX, SYNC};
use super::{c_api, passes_hold, passes_wait, x4_needs};

/// More frame-start waits than returns means MoveWorker has already issued both kicks.
pub fn parked() -> bool {
    c_api::waits() > c_api::wakes()
}

/// Count only successful delayed parks. A teardown or timeout has the distinct result two.
pub fn synced_now() -> i32 {
    if c_api::active() == 0 || c_api::region().fields().mode.get() != SYNC {
        return 0;
    }
    if parked() {
        return 1;
    }
    if c_api::on_region_thread() == 0 {
        return 0;
    }
    // A nowait pass started at the join, the MoveWorker parked: waiting for another park would stall its
    // collection.
    if late_pending() {
        return 1;
    }
    let frequency = os::performance_frequency();
    let start = os::performance_counter();
    loop {
        if x4_needs::tearing_down() {
            return 2;
        }
        let now = os::performance_counter();
        let us = passes_wait::microseconds(start, now, frequency).unwrap_or(RECORD_US);
        if parked() {
            c_api::count_record_wait();
            if us > c_api::record_max() {
                c_api::set_record_max(us);
            }
            return 1;
        }
        if us >= RECORD_US {
            return 2;
        }
        thread::switch_to_thread();
    }
}

/// The join save's quiet window includes both endpoints.
pub fn quiet(tick: u64) -> bool {
    c_api::QUIET_TO.get() != 0 && tick >= c_api::QUIET_FROM.get() && tick <= c_api::QUIET_TO.get()
}

/// Cover an upcoming save without moving the start of an already covering window.
pub fn quiet_at(save: u64, now: u64) -> bool {
    if save == 0 || save < now {
        return false;
    }
    let mut from = save.saturating_sub(BEFORE).max(1);
    if from <= now {
        from = now.wrapping_add(1);
    }
    let through = save.wrapping_add(AFTER);
    let old = c_api::QUIET_TO.get();
    if old != 0 && old.wrapping_add(1) >= from && through <= old {
        return true;
    }
    c_api::QUIET_FROM.set(from);
    c_api::QUIET_TO.set(through);
    true
}

/// Only a synchronized pass with a live task needs the MoveWorker to be parked before the join.
fn need_park() -> bool {
    let traffic = c_api::traffic();
    let region = c_api::region();
    (traffic.fields().mode.get() == SYNC && !traffic.task().is_null())
        || (region.fields().mode.get() == SYNC && !region.task().is_null())
}

/// Parse `X4MP_TRAFFIC_NOWAIT`: unset defaults to `1` (deferred traffic join); `"0"` turns it off, `"1"` or
/// `"2"` selects that mode, and any other non-empty text fails closed to `0`.
pub fn parse_nowait(length: u32, first: u8) -> u32 {
    if length == 0 {
        1
    } else if length == 1 && matches!(first, b'0' | b'1' | b'2') {
        u32::from(first - b'0')
    } else {
        0
    }
}

/// X4MP_TRAFFIC_NOWAIT, read once with the shared patches: default `1`, `"0"` off, `"1"`/`"2"` explicit.
pub fn nowait_prepare() {
    let mut value = [0u8; 4];
    let length = net::environment_variable(c"X4MP_TRAFFIC_NOWAIT", &mut value);
    c_api::NOWAIT.set(parse_nowait(length, value[0]));
}

/// The stride the holds and the region start use: the session's stride (kept active under nowait).
pub fn stride_now() -> u32 {
    c_api::STRIDE.get()
}

/// A deferred frame join not yet collected.
pub fn late_pending() -> bool {
    c_api::late_running() != 0
}

/// Decide which kicks to suppress at the end of the next frame.
fn next_frame(next: u64, parked: bool, own: bool) {
    let traffic = c_api::traffic();
    let region = c_api::region();
    let stride = u64::from(stride_now());
    if stride > 1 && parked && !next.is_multiple_of(stride) {
        traffic.hold();
        region.hold();
    }
    if own && region.fields().held.get() == 0 {
        region.hold();
        c_api::OWN_ONLY.set(region.fields().held.get());
    }
    if parked && quiet(next) && traffic.fields().held.get() == 0 {
        traffic.hold();
        c_api::count_quiet();
    }
}

/// Both passes of the tick joined (traffic, then region unless already joined), then the next frame's holds:
/// the frame join's tail and the whole of a nowait collection.
fn collect(tick: u64, timeout: u32, parked: bool, own: bool, region_joined: bool) -> bool {
    let region = c_api::region();
    if !passes_wait::join(c_api::traffic(), tick, timeout, parked)
        || (!region_joined && !passes_wait::join(region, tick, region.fields().timeout_ms.get(), parked))
    {
        return false;
    }
    next_frame(tick.wrapping_add(1), parked, own);
    true
}

/// Nowait 1: the traffic join may wait for the next step's path release. Only the gate's own frame join (not
/// a load frame, not a hot join's passes), synced traffic, outside a join's quiet window.
fn defer_ok(tick: u64) -> bool {
    c_api::NOWAIT.get() == 1
        && c_api::LATE_FRAME.get() != 0
        && tick != 0
        && tick == gate::tick()
        && c_api::traffic().fields().mode.get() == SYNC
        && !quiet(tick)
        && !quiet(tick.wrapping_add(1))
}

/// Note the tick for the collection at the next step's path release (defer_ok's conditions).
fn defer(tick: u64, timeout: u32) -> bool {
    if !defer_ok(tick) {
        return false;
    }
    c_api::LATE_TIMEOUT.set(timeout);
    c_api::set_late_running(1);
    c_api::set_late_tick(tick as i64);
    c_api::LATE_DEFERS.set(c_api::LATE_DEFERS.get().wrapping_add(1));
    true
}

/// The end of the next step's path release, or the stop: the deferred join collected once. Collected in any
/// frame but the next one fails closed (not at the stop).
pub fn late_finish(stopping: bool) {
    if !late_pending() {
        return;
    }
    let tick = c_api::take_late_tick() as u64;
    if tick == 0 {
        return;
    }
    // the region pass was joined at the frame join
    let joined = collect(tick, c_api::LATE_TIMEOUT.get(), true, true, true);
    c_api::set_late_running(0);
    if joined && !stopping {
        if gate::tick() == tick.wrapping_add(1) {
            c_api::LATE_JOINS.set(c_api::LATE_JOINS.get().wrapping_add(1));
        } else {
            c_api::LATE_BAD.set(c_api::LATE_BAD.get().wrapping_add(1));
            c_api::fail(c"traffic_boundary");
        }
    }
}

/// Join traffic then region, returning the held bytes before either pass is inspected.
pub fn join(tick: u64, timeout: u32) -> bool {
    if let Some(watch) = c_api::join_watch() {
        watch(tick);
    }
    if c_api::active() == 0 {
        return true;
    }
    // A nowait collection still pending at a join: the step's path release did not run (fail closed).
    if late_pending() {
        return c_api::fail(c"traffic_boundary");
    }
    let need = need_park();
    let start = os::tick_count64();
    while need && !parked() {
        if os::tick_count64().wrapping_sub(start) >= u64::from(timeout) {
            return c_api::fail(c"worker");
        }
        thread::switch_to_thread();
    }
    let parked = parked();
    let region = c_api::region();
    let own = c_api::OWN.get() != 0 && parked && region.fields().mode.get() == SYNC;
    if own {
        passes_hold::start_region(tick);
    }
    if passes_hold::give_back() {
        c_api::count_skip();
    }
    // X4MP_TRAFFIC_NOWAIT=1: only the traffic pass is collected at the next step's path release
    // (late_finish). The region pass is joined here, MoveWorker parked, as region 'sync' requires: it makes
    // region cell tempzones; left running across the next frame it made them on one client only (release
    // 9ba4c85d2).
    if own && defer_ok(tick) {
        if !passes_wait::join(region, tick, region.fields().timeout_ms.get(), parked) {
            return false;
        }
        defer(tick, timeout);
        return true;
    }
    collect(tick, timeout, parked, own, false)
}

/// The gate's own frame join: the only join a nowait collection may defer.
pub fn join_frame(tick: u64, timeout: u32, loading: u8) -> bool {
    c_api::LATE_FRAME.set(i32::from(loading == 0));
    let joined = join(tick, timeout);
    c_api::LATE_FRAME.set(0);
    joined
}

/// A selected stride can be repeated during a UI reload, but never changed after issue.
pub fn arm_stride(n: u32) -> bool {
    let synced = c_api::traffic().fields().mode.get() == SYNC || c_api::region().fields().mode.get() == SYNC;
    if c_api::STRIDE.get() != 1 || gate::tick() != 0 {
        return n == c_api::STRIDE.get() && synced;
    }
    if !(1..=STRIDE_MAX).contains(&n) || !synced || !gate::active() || !gate::on_frame_thread() {
        return false;
    }
    c_api::STRIDE.set(n);
    true
}

/// Move responsibility for region pass starts to the join before the first tick.
pub fn arm_region() -> bool {
    if c_api::OWN.get() != 0 {
        return true;
    }
    if c_api::region().fields().mode.get() != SYNC
        || gate::tick() != 0
        || !gate::active()
        || !gate::on_frame_thread()
    {
        return false;
    }
    c_api::OWN.set(1);
    true
}

#[cfg(test)]
mod tests {
    use super::parse_nowait;

    /// Unset defaults to nowait mode 1, `"0"` disables it, `"1"`/`"2"` select explicitly, invalid fails closed.
    #[test]
    fn nowait_defaults_on_and_honors_explicit_overrides() {
        assert_eq!(parse_nowait(0, 0), 1);
        assert_eq!(parse_nowait(1, b'0'), 0);
        assert_eq!(parse_nowait(1, b'1'), 1);
        assert_eq!(parse_nowait(1, b'2'), 2);
        assert_eq!(parse_nowait(1, b'3'), 0);
        assert_eq!(parse_nowait(2, b'1'), 0);
        assert_eq!(parse_nowait(1, b'x'), 0);
    }
}
