//! Phase 1a (`OwnEventBus`, docs/PERFORMANCE-60HZ-PLAN.md): authoritative, lockstep-deterministic
//! ID-keyed event schedule, per-worker command queues, and presentation listener-mutation bus.
//! Switch `X4MP_OWN_EVENTS_BUS`: 0 = off (default), 1 = verify, 2 = replace.
mod listeners;
mod queue;
mod schedule;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

#[allow(unused_imports)]
pub(crate) use listeners::{LISTENER_CAP, ListenerOp, ListenerQueue};
#[allow(unused_imports)]
pub(crate) use queue::{BusOp, COMMIT_SCRATCH_CAP, MAX_WORKERS, QueuedOp, WORKER_CAP, WorkerQueues};
#[allow(unused_imports)]
pub(crate) use schedule::{CAP as SCHEDULE_CAP, EventKey, EventRecord, Schedule, decode_time, encode_time};

/// Environment switch selecting `OwnEventBus` mode: 0 off (default), 1 verify, 2 replace.
const SWITCH_KEY: &CStr = c"X4MP_OWN_EVENTS_BUS";
/// Off mode (default when unset or unrecognized).
const MODE_OFF: u32 = 0;
/// Maximum valid numeric switch mode (`2` = authoritative replace).
const MAX_MODE: u8 = 2;

/// 16-byte aligned zero-initialized static runtime state of `OwnEventBus` (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `mode + 1`: 0 = unread, 1 = off, 2 = verify, 3 = replace.
    mode_plus_one: AtomicU32,
    /// Current lockstep gate tick recorded by `begin_step`.
    tick: AtomicU64,
    /// Authoritative step-thread-owned ID-keyed event schedule.
    schedule: Cell<[Schedule<SCHEDULE_CAP>; 1]>,
    /// Disjoint lock-free per-worker command queues.
    queues: WorkerQueues<MAX_WORKERS, WORKER_CAP>,
    /// Static step-thread scratch buffer for in-place worker-op sorting (zero stack growth).
    commit_scratch: Cell<[QueuedOp; COMMIT_SCRATCH_CAP]>,
    /// Off-thread Presentation/UI listener-mutation FIFO ring.
    listeners: ListenerQueue<LISTENER_CAP>,
    /// Atomic mirror of `Schedule::posted` for cross-thread status row reads.
    posted: AtomicU64,
    /// Atomic mirror of `Schedule::cancelled` for cross-thread status row reads.
    cancelled: AtomicU64,
    /// Atomic mirror of `Schedule::delivered` for cross-thread status row reads.
    delivered: AtomicU64,
    /// Atomic mirror of `Schedule::dead_dropped` for cross-thread status row reads.
    dead_dropped: AtomicU64,
    /// Atomic mirror of `Schedule::overflow` for cross-thread status row reads.
    sched_overflow: AtomicU64,
    /// Cumulative verify-mode delivery mismatch count.
    v_mismatch: AtomicU64,
}

impl State {
    /// All-zero initial state so the full bus stays in `.bss`.
    const fn new() -> Self {
        Self {
            mode_plus_one: AtomicU32::new(0),
            tick: AtomicU64::new(0),
            schedule: Cell::new([Schedule::new()]),
            queues: WorkerQueues::new(),
            commit_scratch: Cell::new([QueuedOp::EMPTY; COMMIT_SCRATCH_CAP]),
            listeners: ListenerQueue::new(),
            posted: AtomicU64::new(0),
            cancelled: AtomicU64::new(0),
            delivered: AtomicU64::new(0),
            dead_dropped: AtomicU64::new(0),
            sched_overflow: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
        }
    }
}

/// Process-wide authoritative event bus state.
static STATE: State = State::new();

/// Parse `X4MP_OWN_EVENTS_BUS` from its returned length and first byte; unset or invalid defaults to 0.
fn parse_mode(len: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MAX_MODE => u32::from(digit),
        _ => MODE_OFF,
    }
}

/// Sync the schedule's step-thread counters into atomic snapshots for `fields(row)`.
fn sync_schedule_counters(sched: &Schedule<SCHEDULE_CAP>) {
    STATE.posted.store(sched.posted(), Relaxed);
    STATE.cancelled.store(sched.cancelled(), Relaxed);
    STATE.delivered.store(sched.delivered(), Relaxed);
    STATE.dead_dropped.store(sched.dead_dropped(), Relaxed);
    STATE.sched_overflow.store(sched.overflow(), Relaxed);
}

/// Compare expected and actual delivered event streams and return the exact mismatch count.
fn compare_delivery(expected: &[EventRecord], actual: &[EventRecord]) -> u32 {
    let common = expected.len().min(actual.len());
    let mut mismatches = expected.len().abs_diff(actual.len());
    for i in 0..common {
        if !expected[i].matches_delivery(&actual[i]) {
            mismatches = mismatches.saturating_add(1);
        }
    }
    mismatches.min(u32::MAX as usize) as u32
}

/// Current `X4MP_OWN_EVENTS_BUS` mode: 0 off (default), 1 verify, 2 replace (cached on first read).
pub(crate) fn mode() -> u32 {
    let raw = STATE.mode_plus_one.load(Acquire);
    if raw != 0 {
        return raw - 1;
    }
    let mut buf = [0u8; 4];
    let len = super::switches::setting(SWITCH_KEY, &mut buf);
    let parsed = parse_mode(len, buf[0]);
    STATE.mode_plus_one.store(parsed + 1, Release);
    parsed
}

/// True when `X4MP_OWN_EVENTS_BUS` is enabled in either verify (1) or replace (2) mode.
pub(crate) fn active() -> bool {
    mode() != MODE_OFF
}

/// Reset runtime bus queues and pending schedule on gate stop; returns true when cleanly stopped.
pub(crate) fn restore() -> bool {
    STATE.schedule.with_mut(|slot| {
        slot[0].clear();
        sync_schedule_counters(&slot[0]);
    });
    STATE.queues.clear();
    STATE.listeners.clear();
    STATE.tick.store(0, Relaxed);
    true
}

/// Record the start of lockstep tick `tick` on the step thread.
pub(crate) fn begin_step(tick: u64) {
    STATE.tick.store(tick, Release);
}

/// Enqueue an event post from simulation `worker` into its disjoint lock-free ring.
pub(crate) fn post_from_worker(worker: usize, rec: EventRecord) -> bool {
    STATE.queues.post(worker, rec)
}

/// Enqueue an event cancellation from simulation `worker` keyed by `(source_rid, local_seq)`.
pub(crate) fn cancel_from_worker(
    worker: usize,
    source_rid: u64,
    local_seq: u32,
    target_rid: u64,
    event_type: u32,
) -> bool {
    STATE.queues.cancel(worker, source_rid, local_seq, target_rid, event_type)
}

/// Enqueue a dead-entity marker from simulation `worker` keyed by `(source_rid, local_seq)`.
pub(crate) fn mark_dead_from_worker(worker: usize, source_rid: u64, local_seq: u32, rid: u64) -> bool {
    STATE.queues.mark_dead(worker, source_rid, local_seq, rid)
}

/// Deterministically merge all worker queues into the authoritative schedule on the step thread.
pub(crate) fn commit_step() -> u32 {
    STATE.schedule.with_mut(|sched| {
        let committed = STATE.commit_scratch.with_mut(|buf| STATE.queues.commit_all(&mut sched[0], buf));
        sync_schedule_counters(&sched[0]);
        committed
    })
}

/// Drain due live events (`due_time <= now`) in canonical `EventKey` order on the step thread.
pub(crate) fn drain_due(now: f64, out: &mut [EventRecord]) -> usize {
    STATE.schedule.with_mut(|sched| {
        let drained = sched[0].drain_due(now, out);
        sync_schedule_counters(&sched[0]);
        drained
    })
}

/// Enqueue a presentation/UI listener mutation from any thread without racing `MoveWorker`.
pub(crate) fn queue_listener_op(op: ListenerOp) -> bool {
    STATE.listeners.enqueue(op)
}

/// Drain queued presentation/UI listener mutations in FIFO order on the step thread.
pub(crate) fn drain_listeners(out: &mut [ListenerOp]) -> usize {
    STATE.listeners.drain(out)
}

/// Compare expected bus deliveries against X4's observed stream, accumulating drift into `evbus_v_mismatch`.
pub(crate) fn verify_delivery(expected: &[EventRecord], actual: &[EventRecord]) -> u32 {
    let diff = compare_delivery(expected, actual);
    if diff != 0 {
        STATE.v_mismatch.fetch_add(u64::from(diff), Relaxed);
    }
    diff
}

/// Append `evbus_*` telemetry fields to the perf status row once the switch has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let raw = STATE.mode_plus_one.load(Relaxed);
    if raw == 0 {
        return;
    }
    let lst_overflow = STATE.listeners.lst_overflow();
    let total_overflow =
        STATE.sched_overflow.load(Relaxed).wrapping_add(STATE.queues.overflow()).wrapping_add(lst_overflow);
    row.uint("evbus_mode", raw - 1);
    row.u64("evbus_posted", STATE.posted.load(Relaxed));
    row.u64("evbus_cancelled", STATE.cancelled.load(Relaxed));
    row.u64("evbus_delivered", STATE.delivered.load(Relaxed));
    row.u64("evbus_dead_dropped", STATE.dead_dropped.load(Relaxed));
    row.u64("evbus_overflow", total_overflow);
    row.u64("evbus_lst_queued", STATE.listeners.queued());
    row.u64("evbus_lst_drained", STATE.listeners.drained());
    row.u64("evbus_lst_overflow", lst_overflow);
    row.u64("evbus_v_mismatch", STATE.v_mismatch.load(Relaxed));
}
