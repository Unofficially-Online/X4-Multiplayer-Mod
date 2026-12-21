//! The main-thread frame boundary and the short wait made on the RegionManager thread. X4MP_TRAFFIC_NOWAIT
//! (test switch, default 0; releases 1e842f988, 9ba4c85d2): 0 joins both passes synchronously at the frame
//! join (before nav_octree and runtime_ids, so MassTrafficUpdateTask cannot race noct_join via
//! traffic_object.build_lanes -> Positional::slot 891); 1 joins the region pass at the frame join and leaves
//! the traffic pass's join to the end of the next step's path release (late_finish), while keeping the
//! session's pass stride active; 2 runs with the synchronous wait.
//! Under `X4MP_SPLIT_ATTENTION=2` when the local player is strictly in a SOLO high-attention bubble (and
//! `X4MP_SOLO_ASYNC_PASSES != 0`, default `1`), `REGION_PASS` (with `mt_pose_done == 1` and `RegionManager`
//! routed to the local ephemeral `AutoIDMap` lane) and `MASS_TRAFFIC` may finish asynchronously without
//! blocking the frame thread, draining synchronously on merge, quiet window, or teardown.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use x4::{gate, net, os, perf_hooks, thread};

use crate::perf::bubble_remerge::autoid_lane;

use super::c_api::PassRef;
use super::types::{AFTER, BEFORE, RECORD_US, STRIDE_MAX, SYNC};
use super::{c_api, passes_hold, passes_wait, stalls_sample, x4_needs};

/// Active split-attention mode required before solo-bubble async passes may engage (`X4MP_SPLIT_ATTENTION=2`).
const SATT_MODE_ACTIVE: u32 = 2;
/// Admitted play boot phase required before solo-bubble async passes may engage (`boot_phase == 3`).
const BOOT_ADMITTED: i32 = 3;
/// Maximum pilot slots tracked by `view_points` (`VIEW_MAX = 8`).
const MAX_VIEW_SLOTS: u32 = 8;
/// Sentinel stored in `SOLO_ASYNC_SWITCH` before `X4MP_SOLO_ASYNC_PASSES` has been read from the environment.
const UNREAD_SOLO: u32 = u32::MAX;

/// Cached `X4MP_SOLO_ASYNC_PASSES` setting (`1` default ON when solo under `satt_mode == 2`, `0` off).
static SOLO_ASYNC_SWITCH: AtomicU32 = AtomicU32::new(UNREAD_SOLO);
/// Previous frame-join solo-async state used to detect `true -> false` merge/quiet transitions.
static PREV_SOLO_ASYNC: AtomicBool = AtomicBool::new(false);
/// `true` while a solo-async `REGION_PASS` was left running across frames with `autoid_lane` armed.
static REGION_ASYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
/// `true` while a solo-async `MASS_TRAFFIC` pass was left running across frames after `late_finish` saw busy.
static TRAFFIC_ASYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
/// Cumulative solo-async `REGION_PASS` frame overlaps avoided.
static SOLO_REGION_OVERLAPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative solo-async `MASS_TRAFFIC` frame overlaps avoided.
static SOLO_TRAFFIC_OVERLAPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative merge-barrier / quiet-window / teardown synchronous drains executed.
static SOLO_DRAINS: AtomicU64 = AtomicU64::new(0);

/// Pure parser for `X4MP_SOLO_ASYNC_PASSES`: unset defaults to `1` (ON), `"0"` disables, `"1"` enables, invalid -> `0`.
pub const fn parse_solo_async(length: u32, first: u8) -> u32 {
    if length == 0 {
        1
    } else if length == 1 && (first == b'0' || first == b'1') {
        (first - b'0') as u32
    } else {
        0
    }
}

/// Read and cache `X4MP_SOLO_ASYNC_PASSES` once per session arm (default `1` = ON when solo under `satt_mode == 2`).
pub fn solo_async_prepare() {
    let mut value = [0u8; 4];
    let length = net::environment_variable(c"X4MP_SOLO_ASYNC_PASSES", &mut value);
    SOLO_ASYNC_SWITCH.store(parse_solo_async(length, value[0]), Ordering::Release);
}

/// Return `true` when `X4MP_SOLO_ASYNC_PASSES` permits solo-bubble async passes (default `true`; `"0"` disables).
pub fn solo_async_enabled() -> bool {
    let cached = SOLO_ASYNC_SWITCH.load(Ordering::Acquire);
    if cached != UNREAD_SOLO {
        return cached != 0;
    }
    solo_async_prepare();
    SOLO_ASYNC_SWITCH.load(Ordering::Acquire) != 0
}

/// Return `true` only when `view_points` has latched the local slot AND zero other slots share its HA bubble.
pub fn local_bubble_is_solo() -> bool {
    let local_slot = crate::determinism::attention::view_points::local_slot_now();
    if local_slot == 0 || local_slot > MAX_VIEW_SLOTS {
        return false;
    }
    let index_of = crate::determinism::attention::view_points::c_api::c_functions::view_index_of_slot;
    if index_of(local_slot) < 0 {
        return false;
    }
    for slot in 1..=MAX_VIEW_SLOTS {
        if slot != local_slot && index_of(slot) >= 0 {
            return false;
        }
    }
    true
}

/// Pure invariant gate for solo-bubble async passes (`REGION_PASS`, `MASS_TRAFFIC`, `SHAPE_ORDER`).
/// All nine safety invariants must hold simultaneously; any violation fails closed to synchronous lockstep.
#[allow(clippy::too_many_arguments)]
pub const fn solo_async_gate(
    switch_on: bool,
    satt_mode: u32,
    satt_split: bool,
    merges_this_tick: u32,
    local_solo: bool,
    boot_phase: i32,
    tick: u64,
    in_quiet: bool,
    tearing_down: bool,
) -> bool {
    switch_on
        && satt_mode == SATT_MODE_ACTIVE
        && satt_split
        && merges_this_tick == 0
        && local_solo
        && boot_phase == BOOT_ADMITTED
        && tick != 0
        && !in_quiet
        && !tearing_down
}

/// Return `true` when solo-bubble async `REGION_PASS`/`MASS_TRAFFIC`/`SHAPE_ORDER` is strictly safe at `tick`.
pub fn solo_async_active(tick: u64) -> bool {
    if !solo_async_enabled() || tick == 0 || gate::boot_phase() != BOOT_ADMITTED {
        return false;
    }
    let satt_mode = perf_hooks::satt_mode();
    if satt_mode != SATT_MODE_ACTIVE {
        return false;
    }
    solo_async_gate(
        true,
        satt_mode,
        perf_hooks::satt_is_split(),
        perf_hooks::satt_merges_this_tick(),
        local_bubble_is_solo(),
        BOOT_ADMITTED,
        tick,
        quiet(tick) || quiet(tick.wrapping_add(1)),
        x4_needs::tearing_down(),
    )
}

/// Return `true` when `hooks_apply::skipped` may suppress its fail-closed `skipped` stop at `tick`.
pub fn solo_traffic_skip_allowed(tick: u64) -> bool {
    solo_async_active(tick)
}

/// Return `true` while a solo-async `REGION_PASS` is running across frames.
pub fn region_async_in_flight() -> bool {
    REGION_ASYNC_IN_FLIGHT.load(Ordering::Acquire)
}

/// Return `true` while a solo-async `MASS_TRAFFIC` pass is running across frames.
pub fn traffic_async_in_flight() -> bool {
    TRAFFIC_ASYNC_IN_FLIGHT.load(Ordering::Acquire)
}

/// Pure decision describing what synchronous drains must execute at a solo <-> merged/quiet transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoloBarrierDecision {
    /// Synchronously drain an in-flight solo-async `MASS_TRAFFIC` pass before proceeding.
    pub drain_traffic: bool,
    /// Synchronously drain an in-flight solo-async `REGION_PASS` before proceeding.
    pub drain_region: bool,
    /// Disarm `autoid_lane`'s `RegionManager` ephemeral scope after `REGION_PASS` is confirmed idle.
    pub disarm_region_autoid: bool,
    /// Record a merge/quiet barrier transition event in telemetry.
    pub record_barrier: bool,
}

/// Evaluate whether leaving solo-async mode requires synchronously draining in-flight passes.
pub const fn evaluate_solo_barrier(
    was_solo: bool,
    solo_now: bool,
    region_in_flight: bool,
    traffic_in_flight: bool,
    region_tid_armed: bool,
) -> SoloBarrierDecision {
    let need_region = !solo_now && (region_in_flight || region_tid_armed);
    let need_traffic = !solo_now && traffic_in_flight;
    SoloBarrierDecision {
        drain_traffic: need_traffic,
        drain_region: need_region,
        disarm_region_autoid: need_region,
        record_barrier: !solo_now && (was_solo || region_in_flight || traffic_in_flight || region_tid_armed),
    }
}

/// Pure predicate checking whether `REGION_PASS` may overlap asynchronously (requires pose latch + autoid protection).
pub const fn region_solo_overlap_ok(solo_now: bool, pose_done: bool, autoid_armed: bool) -> bool {
    solo_now && pose_done && autoid_armed
}

/// Resolve `RegionManager`'s thread ID (if not yet cached) and arm `autoid_lane` ephemeral routing before pass start.
fn arm_region_autoid(region: PassRef) -> bool {
    if region.fields().thread_id.get() == 0 {
        stalls_sample::find_thread(region);
    }
    autoid_lane::begin_region_async(region.fields().thread_id.get())
}

/// Synchronously drain an in-flight solo-async `MASS_TRAFFIC` pass on the exact tick a bubble merges before `Zone::Move`.
pub fn drain_traffic_on_merge(tick: u64) {
    if !TRAFFIC_ASYNC_IN_FLIGHT.load(Ordering::Acquire) {
        return;
    }
    let traffic = c_api::traffic();
    let _ = passes_wait::join(traffic, tick, traffic.fields().timeout_ms.get(), false);
    TRAFFIC_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
    SOLO_DRAINS.fetch_add(1, Ordering::Relaxed);
}

/// Synchronously drain any in-flight solo-async `REGION_PASS`/`MASS_TRAFFIC` pass and disarm `autoid_lane` at stop.
pub fn drain_solo_async() {
    let traffic_was = TRAFFIC_ASYNC_IN_FLIGHT.swap(false, Ordering::AcqRel);
    let region_was = REGION_ASYNC_IN_FLIGHT.swap(false, Ordering::AcqRel);
    let tid_armed = autoid_lane::region_async_tid() != 0;
    PREV_SOLO_ASYNC.store(false, Ordering::Release);
    if !traffic_was && !region_was && !tid_armed {
        return;
    }
    SOLO_DRAINS.fetch_add(1, Ordering::Relaxed);
    let tick = gate::tick();
    if !x4_needs::tearing_down() {
        if traffic_was {
            let traffic = c_api::traffic();
            let _ = passes_wait::join(traffic, tick, traffic.fields().timeout_ms.get(), true);
        }
        if region_was || tid_armed {
            let region = c_api::region();
            let _ = passes_wait::join(region, tick, region.fields().timeout_ms.get(), true);
        }
    }
    autoid_lane::end_region_async();
}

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
    // A nowait or solo-async region pass is running while MoveWorker is not parked: waiting for another park
    // would stall its collection or cause a 20 ms timeout inside RegionManager.
    if late_pending() || region_async_in_flight() {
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

/// Parse `X4MP_TRAFFIC_NOWAIT`: unset defaults to `0` (synchronous join before `noct_join` and `rid_frame`
/// so `MassTrafficUpdateTask` cannot race nav-octree lookups across the join boundary); `"1"` or `"2"`
/// opt into test nowait modes, and any other non-empty text fails closed to `0`.
pub fn parse_nowait(length: u32, first: u8) -> u32 {
    if length == 1 && matches!(first, b'1' | b'2') {
        u32::from(first - b'0')
    } else {
        0
    }
}

/// X4MP_TRAFFIC_NOWAIT and X4MP_SOLO_ASYNC_PASSES, read once with the shared patches.
pub fn nowait_prepare() {
    let mut value = [0u8; 4];
    let length = net::environment_variable(c"X4MP_TRAFFIC_NOWAIT", &mut value);
    c_api::NOWAIT.set(parse_nowait(length, value[0]));
    solo_async_prepare();
}

/// The stride the holds and the region start use: the session's stride (kept active under nowait).
pub fn stride_now() -> u32 {
    c_api::STRIDE.get()
}

/// A deferred frame join not yet collected.
pub fn late_pending() -> bool {
    c_api::late_running() != 0
}

/// Decide which kicks to suppress at the end of the next frame, never holding a pass currently in flight.
fn next_frame_checked(next: u64, parked: bool, own: bool, traffic_in_flight: bool, region_in_flight: bool) {
    let traffic = c_api::traffic();
    let region = c_api::region();
    let stride = u64::from(stride_now());
    if stride > 1 && parked && !next.is_multiple_of(stride) {
        if !traffic_in_flight {
            traffic.hold();
        }
        if !region_in_flight {
            region.hold();
        }
    }
    if own && !region_in_flight && region.fields().held.get() == 0 {
        region.hold();
        c_api::OWN_ONLY.set(region.fields().held.get());
    }
    if parked && !traffic_in_flight && quiet(next) && traffic.fields().held.get() == 0 {
        traffic.hold();
        c_api::count_quiet();
    }
}

/// Decide which kicks to suppress at the end of the next frame when both passes are idle.
fn next_frame(next: u64, parked: bool, own: bool) {
    next_frame_checked(next, parked, own, false, false);
}

/// Both passes of the tick joined (skipping any pass already drained at a barrier), then the next frame's holds.
fn collect_joined(
    tick: u64,
    timeout: u32,
    parked: bool,
    own: bool,
    traffic_joined: bool,
    region_joined: bool,
) -> bool {
    let region = c_api::region();
    if (!traffic_joined && !passes_wait::join(c_api::traffic(), tick, timeout, parked))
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
/// frame but the next one fails closed (not at the stop). When strictly solo under `satt_mode == 2`, a busy
/// `MassTrafficUpdateTask` is left running asynchronously rather than stalling `MoveWorker`.
pub fn late_finish(stopping: bool) {
    if !late_pending() {
        return;
    }
    let tick = c_api::take_late_tick() as u64;
    if tick == 0 {
        return;
    }
    let current_tick = gate::tick();
    let solo = !stopping && solo_async_active(current_tick);
    let joined = if solo {
        let traffic = c_api::traffic();
        let task = traffic.task();
        let mut ok = true;
        if traffic.fields().mode.get() == SYNC && !task.is_null() {
            if traffic.ready(task) {
                TRAFFIC_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
                ok = passes_wait::finish_ready(traffic, tick);
            } else {
                TRAFFIC_ASYNC_IN_FLIGHT.store(true, Ordering::Release);
                traffic.fields().busy.bump();
                SOLO_TRAFFIC_OVERLAPS.fetch_add(1, Ordering::Relaxed);
            }
        }
        if ok {
            next_frame_checked(
                tick.wrapping_add(1),
                true,
                true,
                traffic_async_in_flight(),
                region_async_in_flight(),
            );
        }
        ok
    } else {
        let ok_t = passes_wait::join(c_api::traffic(), tick, c_api::LATE_TIMEOUT.get(), true);
        TRAFFIC_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
        let ok_r = if region_async_in_flight() || autoid_lane::region_async_tid() != 0 {
            SOLO_DRAINS.fetch_add(1, Ordering::Relaxed);
            let region = c_api::region();
            let drained = if x4_needs::tearing_down() {
                true
            } else {
                passes_wait::join(region, tick, region.fields().timeout_ms.get(), true)
            };
            autoid_lane::end_region_async();
            REGION_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
            drained
        } else {
            true
        };
        if ok_t && ok_r {
            next_frame(tick.wrapping_add(1), true, true);
            true
        } else {
            false
        }
    };
    c_api::set_late_running(0);
    if joined && !stopping {
        if current_tick == tick.wrapping_add(1) {
            c_api::LATE_JOINS.set(c_api::LATE_JOINS.get().wrapping_add(1));
        } else {
            c_api::LATE_BAD.set(c_api::LATE_BAD.get().wrapping_add(1));
            c_api::fail(c"traffic_boundary");
        }
    }
}

/// Complete `region` non-blockingly when solo-async overlap is armed: seed RNG and disarm `autoid_lane` if idle,
/// otherwise leave running asynchronously across frames with `autoid_lane` armed.
fn try_finish_region_solo(region: PassRef, task: x4::Address, tick: u64) -> bool {
    if region.ready(task) {
        autoid_lane::end_region_async();
        REGION_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
        passes_wait::finish_ready(region, tick)
    } else {
        REGION_ASYNC_IN_FLIGHT.store(true, Ordering::Release);
        region.fields().busy.bump();
        SOLO_REGION_OVERLAPS.fetch_add(1, Ordering::Relaxed);
        true
    }
}

/// Join traffic then region, returning the held bytes before either pass is inspected.
/// When strictly solo under `satt_mode == 2` with `mt_pose_done == 1` and `RegionManager` ephemeral `AutoIDMap`
/// routing armed, lets slow `REGION_PASS` / `MASS_TRAFFIC` passes finish asynchronously; synchronously drains
/// any in-flight passes on merge, quiet window, or non-frame join.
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
    let traffic = c_api::traffic();
    let region = c_api::region();
    let own = c_api::OWN.get() != 0 && parked && region.fields().mode.get() == SYNC;

    let solo_now = solo_async_active(tick) && c_api::LATE_FRAME.get() != 0;
    let was_solo = PREV_SOLO_ASYNC.swap(solo_now, Ordering::AcqRel);
    let barrier = evaluate_solo_barrier(
        was_solo,
        solo_now,
        region_async_in_flight(),
        traffic_async_in_flight(),
        autoid_lane::region_async_tid() != 0,
    );
    if barrier.record_barrier {
        SOLO_DRAINS.fetch_add(1, Ordering::Relaxed);
    }
    let mut traffic_joined = false;
    let mut region_joined = false;
    if barrier.drain_traffic {
        let ok = passes_wait::join(traffic, tick, timeout, parked);
        TRAFFIC_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
        if !ok {
            if barrier.disarm_region_autoid {
                autoid_lane::end_region_async();
                REGION_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
            }
            return false;
        }
        traffic_joined = true;
    }
    if barrier.drain_region {
        let ok = passes_wait::join(region, tick, region.fields().timeout_ms.get(), parked);
        autoid_lane::end_region_async();
        REGION_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
        if !ok {
            return false;
        }
        region_joined = true;
    }

    // Arm RegionManager ephemeral AutoIDMap routing BEFORE kicking the region pass when solo-async is eligible.
    let region_task = region.task();
    let pose_done = c_api::POSE_DONE.get() != 0;
    let region_can_overlap = solo_now
        && pose_done
        && region.fields().mode.get() == SYNC
        && !region_task.is_null()
        && region_solo_overlap_ok(solo_now, pose_done, arm_region_autoid(region));

    if own {
        passes_hold::start_region(tick);
    }
    if passes_hold::give_back() {
        c_api::count_skip();
    }
    // X4MP_TRAFFIC_NOWAIT=1: only the traffic pass is collected at the next step's path release
    // (late_finish). In shared bubbles the region pass is joined synchronously here; in a verified solo bubble
    // with pose latch + ephemeral AutoIDMap routing armed, a busy region pass overlaps asynchronously.
    if own && defer_ok(tick) {
        if region_can_overlap {
            if !try_finish_region_solo(region, region_task, tick) {
                return false;
            }
        } else if !region_joined
            && !passes_wait::join(region, tick, region.fields().timeout_ms.get(), parked)
        {
            return false;
        }
        defer(tick, timeout);
        return true;
    }
    if solo_now {
        let traffic_task = traffic.task();
        if traffic.fields().mode.get() == SYNC && !traffic_task.is_null() {
            if traffic.ready(traffic_task) {
                TRAFFIC_ASYNC_IN_FLIGHT.store(false, Ordering::Release);
                if !passes_wait::finish_ready(traffic, tick) {
                    return false;
                }
            } else {
                TRAFFIC_ASYNC_IN_FLIGHT.store(true, Ordering::Release);
                traffic.fields().busy.bump();
                SOLO_TRAFFIC_OVERLAPS.fetch_add(1, Ordering::Relaxed);
            }
        }
        if region_can_overlap {
            if !try_finish_region_solo(region, region_task, tick) {
                return false;
            }
        } else if !region_joined
            && !passes_wait::join(region, tick, region.fields().timeout_ms.get(), parked)
        {
            return false;
        }
        next_frame_checked(
            tick.wrapping_add(1),
            parked,
            own,
            traffic_async_in_flight(),
            region_async_in_flight(),
        );
        return true;
    }
    collect_joined(tick, timeout, parked, own, traffic_joined, region_joined)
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
    use super::{
        BOOT_ADMITTED, SATT_MODE_ACTIVE, SoloBarrierDecision, evaluate_solo_barrier, parse_nowait,
        parse_solo_async, region_solo_overlap_ok, solo_async_gate,
    };

    /// Unset defaults to nowait off (`0`) so `MassTrafficUpdateTask` joins before `noct_join`;
    /// `"1"`/`"2"` select explicit test modes, invalid fails closed to `0`.
    #[test]
    fn nowait_defaults_off_and_honors_explicit_overrides() {
        assert_eq!(parse_nowait(0, 0), 0);
        assert_eq!(parse_nowait(1, b'0'), 0);
        assert_eq!(parse_nowait(1, b'1'), 1);
        assert_eq!(parse_nowait(1, b'2'), 2);
        assert_eq!(parse_nowait(1, b'3'), 0);
        assert_eq!(parse_nowait(2, b'1'), 0);
        assert_eq!(parse_nowait(1, b'x'), 0);
    }

    /// `X4MP_SOLO_ASYNC_PASSES` defaults ON (`1`), `"0"` disables cleanly, invalid text fails closed to `0`.
    #[test]
    fn solo_async_switch_defaults_on_and_honors_disable() {
        assert_eq!(parse_solo_async(0, 0), 1);
        assert_eq!(parse_solo_async(1, b'1'), 1);
        assert_eq!(parse_solo_async(1, b'0'), 0);
        assert_eq!(parse_solo_async(1, b'2'), 0);
        assert_eq!(parse_solo_async(2, b'1'), 0);
        assert_eq!(parse_solo_async(1, b'x'), 0);
    }

    /// Solo-async gate activates ONLY when every single safety invariant holds simultaneously.
    #[test]
    fn solo_async_gate_enforces_all_safety_invariants() {
        // Baseline: all invariants satisfied -> allowed.
        assert!(solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, true, BOOT_ADMITTED, 100, false, false));

        // Violating ANY single invariant must fail closed to synchronous lockstep.
        assert!(!solo_async_gate(false, SATT_MODE_ACTIVE, true, 0, true, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, 0, true, 0, true, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, 1, true, 0, true, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, false, 0, true, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 1, true, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, false, BOOT_ADMITTED, 100, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, true, 2, 100, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, true, BOOT_ADMITTED, 0, false, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, true, BOOT_ADMITTED, 100, true, false));
        assert!(!solo_async_gate(true, SATT_MODE_ACTIVE, true, 0, true, BOOT_ADMITTED, 100, false, true));

        // REGION_PASS overlap additionally requires `mt_pose_done == 1` and `autoid_lane` armed.
        assert!(region_solo_overlap_ok(true, true, true));
        assert!(!region_solo_overlap_ok(false, true, true));
        assert!(!region_solo_overlap_ok(true, false, true));
        assert!(!region_solo_overlap_ok(true, true, false));
    }

    /// Leaving solo mode (merge, quiet window, teardown) triggers immediate synchronous drain and autoid disarm.
    #[test]
    fn solo_to_merged_transition_triggers_barrier_drain() {
        // Staying solo -> zero drains.
        assert_eq!(
            evaluate_solo_barrier(true, true, true, true, true),
            SoloBarrierDecision {
                drain_traffic: false,
                drain_region: false,
                disarm_region_autoid: false,
                record_barrier: false,
            }
        );

        // Staying merged with nothing in flight -> zero drains.
        assert_eq!(
            evaluate_solo_barrier(false, false, false, false, false),
            SoloBarrierDecision {
                drain_traffic: false,
                drain_region: false,
                disarm_region_autoid: false,
                record_barrier: false,
            }
        );

        // Solo -> merged while BOTH passes are in flight -> synchronously drain both + disarm autoid_lane!
        assert_eq!(
            evaluate_solo_barrier(true, false, true, true, true),
            SoloBarrierDecision {
                drain_traffic: true,
                drain_region: true,
                disarm_region_autoid: true,
                record_barrier: true,
            }
        );

        // Even if `was_solo` already flipped, any leftover armed region TID still drains and disarms!
        assert_eq!(
            evaluate_solo_barrier(false, false, false, false, true),
            SoloBarrierDecision {
                drain_traffic: false,
                drain_region: true,
                disarm_region_autoid: true,
                record_barrier: true,
            }
        );

        // Solo -> merged with only traffic in flight -> drains traffic cleanly.
        assert_eq!(
            evaluate_solo_barrier(true, false, false, true, false),
            SoloBarrierDecision {
                drain_traffic: true,
                drain_region: false,
                disarm_region_autoid: false,
                record_barrier: true,
            }
        );
    }
}
