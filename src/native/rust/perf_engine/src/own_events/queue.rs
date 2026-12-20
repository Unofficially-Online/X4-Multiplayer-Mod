//! Per-worker lock-free event command queues and deterministic step-barrier commit.
//! Workers push into disjoint SPSC rings; `commit_all` collects, heap-sorts in place by
//! `(source_rid, local_seq)`, and applies to `Schedule` for worker-count-invariant state.
use core::cmp::Ordering;
use core::sync::atomic::{
    AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

use super::schedule::{EventRecord, Schedule};

/// Maximum number of concurrent simulation workers supported by the bus.
pub(crate) const MAX_WORKERS: usize = 8;
/// Default per-worker ring capacity in the runtime static bus.
pub(crate) const WORKER_CAP: usize = 1024;
/// Static commit-scratch capacity guaranteeing every queued worker op fits without stack growth.
pub(crate) const COMMIT_SCRATCH_CAP: usize = MAX_WORKERS * WORKER_CAP;

/// One deterministic event-bus mutation emitted by a simulation worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BusOp {
    /// Post a scheduled event record into the authoritative schedule.
    Post(EventRecord),
    /// Cancel all pending events matching `(target_rid, event_type)`.
    Cancel {
        /// Target entity runtime ID whose pending events are removed.
        target_rid: u64,
        /// Event kind identifier to cancel.
        event_type: u32,
    },
    /// Mark a runtime ID dead so its events drop at delivery time.
    MarkDead {
        /// Runtime ID of the destroyed entity.
        rid: u64,
    },
}

/// One worker operation tagged with its deterministic `(source_rid, local_seq)` commit order key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QueuedOp {
    /// Originating entity runtime ID for cross-worker deterministic sorting.
    pub(crate) source_rid: u64,
    /// Per-source local sequence number for deterministic ordering within a step.
    pub(crate) local_seq: u32,
    /// Operation payload to apply at the commit barrier.
    pub(crate) op: BusOp,
}

impl QueuedOp {
    /// Zero-initialized operation sentinel for static `.bss` storage.
    pub(crate) const EMPTY: Self = Self { source_rid: 0, local_seq: 0, op: BusOp::Post(EventRecord::EMPTY) };
}

/// One disjoint lock-free SPSC ring owned by a single worker producer and the step-thread consumer.
struct WorkerRing<const CAP: usize> {
    /// Ring payload slots, written by the owning worker and read at the commit barrier.
    slots: Cell<[QueuedOp; CAP]>,
    /// Monotonic consumer cursor (step thread only).
    head: AtomicUsize,
    /// Monotonic producer cursor (owning worker only).
    tail: AtomicUsize,
    /// Fail-closed overflow counter for this worker ring.
    overflow: AtomicU64,
}

impl<const CAP: usize> WorkerRing<CAP> {
    /// An empty zero-initialized worker ring.
    const fn new() -> Self {
        Self {
            slots: Cell::new([QueuedOp::EMPTY; CAP]),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            overflow: AtomicU64::new(0),
        }
    }

    /// Push `item` from the owning worker; fails closed and increments `overflow` when full.
    fn push(&self, item: QueuedOp) -> bool {
        if CAP == 0 {
            self.overflow.fetch_add(1, Relaxed);
            return false;
        }
        let tail = self.tail.load(Relaxed);
        let head = self.head.load(Acquire);
        if tail.wrapping_sub(head) >= CAP {
            self.overflow.fetch_add(1, Relaxed);
            return false;
        }
        self.slots.set_at(tail % CAP, item);
        self.tail.store(tail.wrapping_add(1), Release);
        true
    }

    /// Pop the next queued operation on the step thread; returns `None` when empty.
    fn pop(&self) -> Option<QueuedOp> {
        if CAP == 0 {
            return None;
        }
        let head = self.head.load(Relaxed);
        let tail = self.tail.load(Acquire);
        if head == tail {
            return None;
        }
        let item = self.slots.at(head % CAP);
        self.head.store(head.wrapping_add(1), Release);
        Some(item)
    }

    /// Discard any unread entries on the step thread when no workers are running.
    fn clear(&self) {
        self.head.store(0, Relaxed);
        self.tail.store(0, Release);
    }

    /// Total fail-closed overflows recorded by this ring.
    fn overflow(&self) -> u64 {
        self.overflow.load(Relaxed)
    }
}

/// Set of `W` disjoint lock-free worker command queues merged deterministically at commit.
pub(crate) struct WorkerQueues<const W: usize, const CAP: usize> {
    /// Disjoint per-worker SPSC rings indexed by worker ID `0..W`.
    rings: [WorkerRing<CAP>; W],
    /// Overflows from out-of-range worker indices or undersized commit scratch buffers.
    overflow: AtomicU64,
}

impl<const W: usize, const CAP: usize> WorkerQueues<W, CAP> {
    /// Empty zero-initialized worker queues suitable for static `.bss` or stack tests.
    pub(crate) const fn new() -> Self {
        Self { rings: [const { WorkerRing::new() }; W], overflow: AtomicU64::new(0) }
    }

    /// Enqueue `item` into `worker`'s disjoint ring; fails closed when `worker >= W` or full.
    pub(crate) fn push(&self, worker: usize, item: QueuedOp) -> bool {
        let Some(ring) = self.rings.get(worker) else {
            self.overflow.fetch_add(1, Relaxed);
            return false;
        };
        ring.push(item)
    }

    /// Enqueue a `Post` operation from `worker` keyed by `(rec.source_rid, rec.local_seq)`.
    pub(crate) fn post(&self, worker: usize, rec: EventRecord) -> bool {
        self.push(
            worker,
            QueuedOp { source_rid: rec.source_rid, local_seq: rec.local_seq, op: BusOp::Post(rec) },
        )
    }

    /// Enqueue a `Cancel` operation from `worker` keyed by `(source_rid, local_seq)`.
    pub(crate) fn cancel(
        &self,
        worker: usize,
        source_rid: u64,
        local_seq: u32,
        target_rid: u64,
        event_type: u32,
    ) -> bool {
        self.push(worker, QueuedOp { source_rid, local_seq, op: BusOp::Cancel { target_rid, event_type } })
    }

    /// Enqueue a `MarkDead` operation from `worker` keyed by `(source_rid, local_seq)`.
    pub(crate) fn mark_dead(&self, worker: usize, source_rid: u64, local_seq: u32, rid: u64) -> bool {
        self.push(worker, QueuedOp { source_rid, local_seq, op: BusOp::MarkDead { rid } })
    }

    /// Collect every queued worker op into `scratch`, sort by `(source_rid, local_seq)`, and apply to `schedule`.
    /// Returns the number of operations applied; any excess past `scratch.len()` fails closed into `overflow`.
    pub(crate) fn commit_all<const S: usize>(
        &self,
        schedule: &mut Schedule<S>,
        scratch: &mut [QueuedOp],
    ) -> u32 {
        let mut count = 0usize;
        for ring in &self.rings {
            while let Some(item) = ring.pop() {
                if count < scratch.len() {
                    scratch[count] = item;
                    count += 1;
                } else {
                    self.overflow.fetch_add(1, Relaxed);
                }
            }
        }
        heapsort_ops(&mut scratch[..count]);
        for item in &scratch[..count] {
            match item.op {
                BusOp::Post(rec) => {
                    let _ = schedule.push(rec);
                }
                BusOp::Cancel { target_rid, event_type } => {
                    let _ = schedule.cancel_by_target_and_type(target_rid, event_type);
                }
                BusOp::MarkDead { rid } => {
                    let _ = schedule.mark_dead(rid);
                }
            }
        }
        count.min(u32::MAX as usize) as u32
    }

    /// Discard all unread entries across every worker ring (step thread, when idle).
    pub(crate) fn clear(&self) {
        for ring in &self.rings {
            ring.clear();
        }
    }

    /// Total fail-closed overflows across all worker rings and commit scratch bounds.
    pub(crate) fn overflow(&self) -> u64 {
        let mut total = self.overflow.load(Relaxed);
        for ring in &self.rings {
            total = total.wrapping_add(ring.overflow());
        }
        total
    }
}

/// Deterministic tie-breaker tuple for equal `(source_rid, local_seq)` pairs, independent of worker index.
fn op_tie_key(op: &BusOp) -> (u8, u64, u64, u32, u64, u32) {
    match *op {
        BusOp::Post(rec) => {
            (0, rec.key.due_bits, rec.key.target_rid, rec.key.event_type, rec.payload, rec.flags)
        }
        BusOp::Cancel { target_rid, event_type } => (1, 0, target_rid, event_type, 0, 0),
        BusOp::MarkDead { rid } => (2, 0, rid, 0, 0, 0),
    }
}

/// Strict total order on queued ops: primary `(source_rid, local_seq)`, deterministic payload tie-break.
fn cmp_op(a: &QueuedOp, b: &QueuedOp) -> Ordering {
    (a.source_rid, a.local_seq)
        .cmp(&(b.source_rid, b.local_seq))
        .then_with(|| op_tie_key(&a.op).cmp(&op_tie_key(&b.op)))
}

/// Iterative max-heap sift-down for in-place `heapsort_ops`.
fn sift_down_max(ops: &mut [QueuedOp], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let right = left + 1;
        let mut largest = left;
        if right < end && cmp_op(&ops[right], &ops[left]).is_gt() {
            largest = right;
        }
        if cmp_op(&ops[largest], &ops[root]).is_gt() {
            ops.swap(root, largest);
            root = largest;
        } else {
            break;
        }
    }
}

/// In-place iterative heap sort of `ops` by `(source_rid, local_seq)` with zero heap allocation.
pub(crate) fn heapsort_ops(ops: &mut [QueuedOp]) {
    let n = ops.len();
    if n < 2 {
        return;
    }
    for i in (0..n / 2).rev() {
        sift_down_max(ops, i, n);
    }
    for end in (1..n).rev() {
        ops.swap(0, end);
        sift_down_max(ops, 0, end);
    }
}
