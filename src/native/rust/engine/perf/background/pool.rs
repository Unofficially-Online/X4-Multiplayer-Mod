//! One persistent pool for one outstanding batch. The frame thread is the sole producer.
//! A wake publishes every frozen input. An idle flag publishes the helper's entire output.
//! The events are only parking aids. A stale completion signal cannot authorize publication.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use x4::thread::{self, Handle, WAIT_FOREVER, WAIT_SIGNALLED};
use x4::{Address, Cell, guard, os};

use super::{Batch, KINDS};

/// Leave space for the frame thread and the engine's own jobs on the reference machine.
pub(super) const LIMIT: usize = 8;
/// Waiting for work or finished writing this generation.
const IDLE: u32 = 0;
/// Read the published batch.
const RUN: u32 = 1;
/// No more reads. Exit before handles are closed.
const EXIT: u32 = 2;

/// Measured around a whole run of chunks of one kind on one worker.
#[derive(Clone, Copy, Default)]
pub(super) struct Cost {
    /// Kernel and user time, in nanoseconds. Windows charges this in coarse increments.
    pub cpu: u64,
    /// Blocks for which the OS could not supply CPU time.
    pub missed: u64,
    /// Last result written, on the same monotonic clock as the frame boundary.
    pub end: u64,
    /// Number of completed chunks.
    pub chunks: u64,
}

impl Cost {
    /// Merge worker totals without adding overlapping wall times.
    fn add(&mut self, part: Self) {
        self.cpu += part.cpu;
        self.missed += part.missed;
        self.end = self.end.max(part.end);
        self.chunks += part.chunks;
    }
}

/// Stable handles from startup to thread exit. Only the worker writes its result while running.
struct Worker {
    /// Auto-reset start event.
    wake: Cell<Option<Handle>>,
    /// Auto-reset completion event.
    done: Cell<Option<Handle>>,
    /// Observe unexpected thread exit as well as normal completion.
    thread: Cell<Option<Handle>>,
    /// Job handoff and completion fence.
    state: AtomicU32,
    /// Metrics for the last completed batch.
    costs: Cell<[Cost; KINDS]>,
}

/// Slots are allocated once. No allocation, locks or OS calls per item.
static WORKERS: [Worker; LIMIT] = [const {
    Worker {
        wake: Cell::new(None),
        done: Cell::new(None),
        thread: Cell::new(None),
        state: AtomicU32::new(IDLE),
        costs: Cell::new([Cost { cpu: 0, missed: 0, end: 0, chunks: 0 }; KINDS]),
    }
}; LIMIT];
/// Published once before waking any helper and immutable until every helper has joined.
static INPUT: Cell<Batch> = Cell::new(Batch::EMPTY);
/// Only ownership of chunks is dynamic. The boundaries are fixed by the source.
static NEXT: [AtomicUsize; KINDS] = [const { AtomicUsize::new(0) }; KINDS];
/// Number of helpers started, including any that could not be woken this step.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Number of helpers actually woken for the batch currently in flight (`<= COUNT`).
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
/// Worker-0 thread ID once pinned to the presentation lane (`0` before start or after stop).
static PRES_PINNED_TID: AtomicU32 = AtomicU32::new(0);
/// Metrics for chunks drained inline by the frame thread (`X4MP_HELPER_POOL` bit 8).
static OWNER_COSTS: Cell<[Cost; KINDS]> = Cell::new([Cost { cpu: 0, missed: 0, end: 0, chunks: 0 }; KINDS]);
/// One generation at a time: a second submit before the join is refused.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Thread ID of pool worker 0 after its presentation-lane pin (0 when not running).
pub(super) fn pres_pinned_tid() -> u32 {
    PRES_PINNED_TID.load(Ordering::Acquire)
}

/// Choose how many helpers to wake for `total_chunks` disjoint chunks given `pool_size` workers.
pub(super) fn active_workers_for(total_chunks: usize, pool_size: usize) -> usize {
    if pool_size == 0 { 0 } else { total_chunks.clamp(1, pool_size) }
}

/// GetThreadTimes returns kernel + user in units of 100 ns.
fn cpu() -> Option<u64> {
    thread::current().times().map(|(kernel, user)| (kernel + user) * 100)
}

/// Drain one kind. Claim indices, never objects. The half-open ranges also fix the short tail.
fn drain(batch: &Batch, kind: usize) -> Cost {
    let mut cost = Cost::default();
    let Some(job) = batch.jobs[kind] else { return cost };
    let next = || NEXT[kind].fetch_add(1, Ordering::Relaxed);
    let mut index = next();
    if index >= job.chunks() {
        return cost;
    }
    let before = cpu();
    while index < job.chunks() {
        let first = index * job.width;
        (job.run)(first, first.saturating_add(job.width).min(job.items));
        cost.chunks += 1;
        index = next();
    }
    cost.end = os::now_ns();
    match before.zip(cpu()) {
        Some((a, b)) => cost.cpu = b.saturating_sub(a),
        None => cost.missed = 1,
    }
    cost
}

/// Stagger first choices so a large path batch cannot queue all radar and AI work behind it.
/// Worker 0 serves every single-chunk picture job and pins itself once to the presentation lane;
/// workers `1..N` pin themselves once to the background lane (E-cores on hybrid Intel CPUs) so
/// multi-chunk background jobs never preempt `MoveWorker` or `PATH_PARALLEL` on P-cores.
extern "system" fn worker(argument: Address) -> u32 {
    let i = argument.value() - 1;
    let slot = &WORKERS[i];
    let (Some(wake), Some(done)) = (slot.wake.get(), slot.done.get()) else { return 1 };
    if i == 0 {
        let _ = x4::perf_hooks::pin_pres_thread();
        PRES_PINNED_TID.store(os::thread_id(), Ordering::Release);
    } else {
        let _ = x4::perf_hooks::pin_bg_thread();
    }
    while wake.wait(WAIT_FOREVER) == WAIT_SIGNALLED {
        match slot.state.load(Ordering::Acquire) {
            EXIT => return 0,
            RUN => {}
            _ => return 1,
        }
        let batch = INPUT.get();
        let mut costs = [Cost::default(); KINDS];
        crate::perf::helpers::flight_add(1);
        guard::finally(
            || {
                for offset in 0..KINDS {
                    let kind = (i + offset) % KINDS;
                    costs[kind] = drain(&batch, kind);
                }
            },
            || crate::perf::helpers::flight_sub(1),
        );
        slot.costs.set(costs);
        slot.state.store(IDLE, Ordering::Release);
        if !done.set() {
            return 1;
        }
    }
    1
}

/// Install all requested workers or report a failed arm. Never change job selection on a short pool.
pub(super) fn start(count: usize) -> bool {
    if !(1..=LIMIT).contains(&count) || size() != 0 {
        return false;
    }
    for (i, slot) in WORKERS[..count].iter().enumerate() {
        slot.wake.set(thread::event_create(false, false));
        slot.done.set(thread::event_create(false, false));
        slot.state.store(IDLE, Ordering::Release);
        if slot.wake.get().is_some() && slot.done.get().is_some() {
            slot.thread.set(thread::start(0, worker, Address::new(i + 1), 0));
        }
        COUNT.store(i + 1, Ordering::Release);
        if slot.thread.get().is_none() {
            stop();
            return false;
        }
    }
    true
}

/// Actual worker count for status and for testing unequal pools.
pub(super) fn size() -> usize {
    COUNT.load(Ordering::Acquire)
}

/// Serialize the two producers. Wake only `min(total_chunks, size())` helpers so single-chunk picture jobs
/// wake solely worker 0 (pinned to the presentation core) without contending against `PATH_PARALLEL`.
pub(super) fn submit(batch: Batch) -> bool {
    let total_workers = size();
    if total_workers == 0 || BUSY.swap(true, Ordering::AcqRel) {
        return false;
    }
    let active = active_workers_for(batch.total_chunks(), total_workers);
    OWNER_COSTS.set([Cost::default(); KINDS]);
    INPUT.set(batch);
    for cursor in &NEXT {
        cursor.store(0, Ordering::Relaxed);
    }
    ACTIVE.store(active, Ordering::Release);
    for (idx, slot) in WORKERS[..active].iter().enumerate() {
        slot.state.store(RUN, Ordering::Release);
        if !slot.wake.get().is_some_and(Handle::set) {
            slot.state.store(IDLE, Ordering::Release);
            ACTIVE.store(idx, Ordering::Release);
            join();
            ACTIVE.store(0, Ordering::Release);
            BUSY.store(false, Ordering::Release);
            return false;
        }
    }
    true
}

/// Only block for a helper that has not published its result. Also observe a lost worker.
fn wait(slot: &Worker) -> bool {
    while slot.state.load(Ordering::Acquire) == RUN {
        let (Some(done), Some(worker)) = (slot.done.get(), slot.thread.get()) else { return false };
        if thread::wait_any(&[done, worker], WAIT_FOREVER) != WAIT_SIGNALLED {
            return false;
        }
    }
    true
}

/// Complete every woken worker for the active batch even after a fault. A failed join never permits apply.
pub(super) fn join() -> bool {
    join_helping(false)
}

/// Complete every woken worker; when `can_help` and `X4MP_HELPER_POOL` bit 8 are on, the frame thread first
/// drains unclaimed value-only chunks inline. Always releases `pipe_events::LOCK` around the wait.
pub(super) fn join_helping(can_help: bool) -> bool {
    if can_help && crate::perf::helpers::inline_take_on() {
        let batch = INPUT.get();
        let mut mine = [Cost::default(); KINDS];
        let mut taken = 0u64;
        for (kind, slot) in mine.iter_mut().enumerate() {
            *slot = drain(&batch, kind);
            taken += slot.chunks;
        }
        OWNER_COSTS.set(mine);
        crate::perf::helpers::record_taken_bg(taken);
    }
    let active = ACTIVE.load(Ordering::Acquire).min(size());
    let mut ok = true;
    let wait_start = os::now_ns();
    crate::perf::pipe_events::unlocked(|| {
        for slot in &WORKERS[..active] {
            ok &= wait(slot);
        }
    });
    crate::perf::helpers::record_wait_bg(os::now_ns().saturating_sub(wait_start));
    ok
}

/// Reduce after the wait timer has stopped, off the measured wait path.
pub(super) fn costs() -> [Cost; KINDS] {
    let active = ACTIVE.load(Ordering::Acquire).min(size());
    let mut total = OWNER_COSTS.get();
    OWNER_COSTS.set([Cost::default(); KINDS]);
    for slot in &WORKERS[..active] {
        for (dst, src) in total.iter_mut().zip(slot.costs.get()) {
            dst.add(src);
        }
    }
    ACTIVE.store(0, Ordering::Release);
    BUSY.store(false, Ordering::Release);
    total
}

/// Drain, exit, join, then close. Retain failed handles for the next restore attempt.
pub(super) fn stop() -> bool {
    let mut ok = true;
    for slot in &WORKERS[..size()] {
        if let Some(handle) = slot.thread.get() {
            wait(slot);
            slot.state.store(EXIT, Ordering::Release);
            if !slot.wake.get().is_some_and(Handle::set) || handle.wait(WAIT_FOREVER) != WAIT_SIGNALLED {
                ok = false;
                continue;
            }
            handle.close();
            slot.thread.set(None);
        }
        for event in [&slot.wake, &slot.done] {
            if let Some(handle) = event.get() {
                handle.close();
                event.set(None);
            }
        }
    }
    if ok {
        COUNT.store(0, Ordering::Release);
        ACTIVE.store(0, Ordering::Release);
        PRES_PINNED_TID.store(0, Ordering::Release);
        BUSY.store(false, Ordering::Release);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::background::Job;

    /// Thread ID observed by the single-chunk worker wakeup test.
    static SINGLE_TID: AtomicU32 = AtomicU32::new(0);
    /// Invocation counter for the single-chunk worker wakeup test.
    static SINGLE_CALLS: AtomicU32 = AtomicU32::new(0);

    /// Record worker thread ID on a 1-chunk picture-like batch.
    fn single_chunk_job(first: usize, end: usize) {
        if first == 0 && end == 1 {
            SINGLE_TID.store(os::thread_id(), Ordering::Release);
            SINGLE_CALLS.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Targeted worker wakeup wakes only 1 worker for a single-chunk picture job and scales up to pool size.
    #[test]
    fn targeted_wakeup_clamps_to_chunks_and_pool_size() {
        assert_eq!(active_workers_for(1, 0), 0);
        assert_eq!(active_workers_for(0, 7), 1);
        assert_eq!(active_workers_for(1, 7), 1);
        assert_eq!(active_workers_for(2, 7), 2);
        assert_eq!(active_workers_for(7, 7), 7);
        assert_eq!(active_workers_for(32, 7), 7);
        assert_eq!(active_workers_for(5, 3), 3);
    }

    /// End-to-end pool test: single-chunk jobs execute exclusively on worker 0 (pinned tid), and full fixture passes.
    #[test]
    fn single_chunk_runs_on_worker_zero_and_fixture_passes() {
        assert!(super::super::tests::selftest());
        SINGLE_TID.store(0, Ordering::Release);
        SINGLE_CALLS.store(0, Ordering::Relaxed);
        assert!(start(4));
        let mut batch = Batch::EMPTY;
        batch.tick = 99;
        batch.jobs[4] = Some(Job { width: 1, run: single_chunk_job, items: 1 });
        assert_eq!(batch.total_chunks(), 1);
        assert!(submit(batch));
        assert_eq!(ACTIVE.load(Ordering::Acquire), 1);
        assert!(join());
        let total = costs();
        assert_eq!(total[4].chunks, 1);
        assert_eq!(SINGLE_CALLS.load(Ordering::Relaxed), 1);
        assert_ne!(SINGLE_TID.load(Ordering::Acquire), 0);
        assert_eq!(SINGLE_TID.load(Ordering::Acquire), pres_pinned_tid());
        assert!(stop());
        assert_eq!(pres_pinned_tid(), 0);
    }
}
