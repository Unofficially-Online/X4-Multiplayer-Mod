//! The radar pass published by the gate: in its frame and waited for (gravidar_frame), kicked and joined after the
//! pathing join (gravidar_kick, gravidar_join), drained once at boot (gravidar_boot_drain); and X4's own publish,
//! deferred while the session runs (gravidar_defer, thunk slot 704).
use x4::c::Opaque;
use x4::data::gravidar;
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, image, os};

use super::c_api;
use super::state::STATE;
use super::thread_set::{self, thread_prepare};
use super::types::{BOOT_DRAIN_WAIT_MS, PublishFn};
use crate::determinism::scripts::radar::radar_walk;

/// One more failure (C's InterlockedIncrement64(&gravidar_failures)).
pub fn failure_count() {
    STATE.failures.fetch_add(1, Ordering::SeqCst);
}

/// The worker as X4's publish takes it.
fn worker_arg(worker: Address) -> Opaque {
    Opaque::of_value(worker.value())
}

/// Publish the gated pass and wait for it, the radar thread prepared first: true when the pass ran within
/// `timeout_ms` (C's gravidar_frame). The frame flag is put back also when X4 throws.
pub fn frame(original: PublishFn, worker: Address, timeout_ms: u32) -> bool {
    if !c_api::wait(worker, timeout_ms) || !thread_prepare() {
        return false;
    }
    let previous = STATE.in_frame.swap(1, Ordering::SeqCst);
    guard::finally_flow(
        || {
            original(worker_arg(worker), 0);
            STATE.frames.bump();
            Flow::Done(c_api::wait(worker, timeout_ms))
        },
        |abnormal| {
            let error = os::last_error();
            STATE.in_frame.swap(previous, Ordering::SeqCst);
            if abnormal {
                failure_count();
            }
            os::set_last_error(error);
        },
    )
}

/// Publish the gated pass without waiting for it: it runs beside the pathing pass and is joined after it
/// (C's gravidar_kick). The frame flag stays set until the join (cleared here only when X4 throws).
pub fn kick(original: PublishFn, worker: Address, timeout_ms: u32) -> bool {
    if !c_api::wait(worker, timeout_ms) || !thread_prepare() {
        return false;
    }
    STATE.in_frame.swap(1, Ordering::SeqCst);
    guard::finally_flow(
        || {
            original(worker_arg(worker), 0);
            STATE.frames.bump();
            STATE.overlap.kicks.bump();
            STATE.overlap.pending.set(1);
            crate::perf::helpers::flight_add(1);
            Flow::Done(true)
        },
        |abnormal| {
            if abnormal {
                failure_count();
                STATE.in_frame.swap(0, Ordering::SeqCst);
            }
        },
    )
}

/// After the pathing join: the kicked pass waited for and its wait measured; true when done or none was
/// kicked, false on a timeout or a changed worker (C's gravidar_join).
pub fn join(worker: Address, timeout_ms: u32) -> bool {
    let overlap = &STATE.overlap;
    if overlap.pending.get() == 0 {
        return true;
    }
    let started = os::performance_counter();
    let ready = worker.offset(gravidar::IDLE).load_plain::<u8>();
    let ok = c_api::wait(worker, timeout_ms);
    let ended = os::performance_counter();
    let frequency = os::performance_frequency();
    let wait_us = if frequency != 0 {
        (ended.wrapping_sub(started).wrapping_mul(1_000_000) / frequency) as u64
    } else {
        0
    };
    overlap.wait_us.set(wait_us);
    overlap.sum_wait_us.set(overlap.sum_wait_us.get().wrapping_add(wait_us));
    overlap.idle.set(overlap.idle.get().wrapping_add(u64::from(ready == 1)));
    overlap.pending.set(0);
    crate::perf::helpers::flight_sub(1);
    STATE.in_frame.swap(0, Ordering::SeqCst);
    overlap.joins.bump();
    if ok {
        c_api::players_done();
    }
    if ok {
        c_api::shadow_verify(worker);
    }
    ok
}

/// Boot phase 3 entered: wait once for an idle worker before frame 1, so a pass in flight at the load posts
/// nothing around tick 1 (C's gravidar_boot_drain).
pub fn boot_drain() -> bool {
    let worker = image::load_global(&gravidar::global::INSTANCE);
    if worker.is_null() {
        return false;
    }
    let ok = c_api::wait(worker, BOOT_DRAIN_WAIT_MS);
    if ok {
        let dropped = thread_set::clear_command_list_locked(worker);
        if dropped != 0 {
            STATE
                .thread
                .again_queue_dropped
                .set(STATE.thread.again_queue_dropped.get().wrapping_add(dropped));
        }
        STATE.boot.drains.bump();
    }
    ok
}

/// X4's MoveWorker publish, through thunk slot 704: nothing while the session runs (a reset then is a failure);
/// while the load completes with the time sync on, a plain publish is skipped (C's gravidar_defer).
pub fn defer(worker: Opaque, reset: u8) {
    if gate::active() && gate::boot_phase() == 3 {
        if reset != 0 {
            failure_count();
        }
        return;
    }
    // An ungated pass while the load completes raced the first gated frame: with the time sync, it waits.
    if STATE.thread.time_sync.load(Ordering::Relaxed) != 0
        && gate::active()
        && gate::boot_mode() != 0
        && (gate::boot_phase() == 1 || gate::boot_phase() == 2)
    {
        if reset == 0 {
            STATE.boot.skipped.bump();
            return;
        }
        STATE.boot.resets.bump();
    }
    let _ = thread_set::early_clamp();
    radar_walk::pass_begins();
    gravidar::function::PUBLISH_RESULTS.as_c_fn::<PublishFn>()(worker, reset);
}
