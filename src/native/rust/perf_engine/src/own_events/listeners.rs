//! Lock-free presentation and UI listener-mutation queue drained on the step thread.
//! Decouples off-thread UI/Render listener add/remove calls (X4's 7 listener-table entry points)
//! from `MoveWorker`, preserving FIFO order and failing closed on overflow.
use core::sync::atomic::{
    AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

/// Default runtime capacity of the presentation/UI listener-mutation ring.
pub(crate) const LISTENER_CAP: usize = 2048;

/// One listener-table mutation submitted by the off-thread Presentation or UI pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListenerOp {
    /// Register `listener_rid` for `event_type` notifications emitted by `source_rid`.
    AddListener {
        /// Event source entity runtime ID.
        source_rid: u64,
        /// Listener entity runtime ID.
        listener_rid: u64,
        /// Event kind identifier.
        event_type: u32,
    },
    /// Unregister `listener_rid` from `event_type` notifications emitted by `source_rid`.
    RemoveListener {
        /// Event source entity runtime ID.
        source_rid: u64,
        /// Listener entity runtime ID.
        listener_rid: u64,
        /// Event kind identifier.
        event_type: u32,
    },
}

impl ListenerOp {
    /// Zero-initialized operation sentinel for static `.bss` storage.
    pub(crate) const EMPTY: Self = Self::AddListener { source_rid: 0, listener_rid: 0, event_type: 0 };
}

/// Bounded lock-free MPSC FIFO ring for off-thread listener mutations, drained on the step thread.
pub(crate) struct ListenerQueue<const CAP: usize> {
    /// Ring payload slots indexed by `pos % CAP`.
    slots: Cell<[ListenerOp; CAP]>,
    /// Per-slot round/publication parity (`2 * round` = writable, `2 * round + 1` = readable).
    lap: [AtomicUsize; CAP],
    /// Monotonic producer claim cursor.
    tail: AtomicUsize,
    /// Monotonic step-thread drain cursor.
    head: AtomicUsize,
    /// Total listener mutations successfully enqueued.
    queued: AtomicU64,
    /// Total listener mutations drained at the step barrier.
    drained: AtomicU64,
    /// Total enqueue attempts rejected because the ring was full.
    lst_overflow: AtomicU64,
}

impl<const CAP: usize> ListenerQueue<CAP> {
    /// An empty zero-initialized listener queue suitable for static `.bss` or stack tests.
    pub(crate) const fn new() -> Self {
        Self {
            slots: Cell::new([ListenerOp::EMPTY; CAP]),
            lap: [const { AtomicUsize::new(0) }; CAP],
            tail: AtomicUsize::new(0),
            head: AtomicUsize::new(0),
            queued: AtomicU64::new(0),
            drained: AtomicU64::new(0),
            lst_overflow: AtomicU64::new(0),
        }
    }

    /// Enqueue `op` from any presentation/UI thread; fails closed and increments `lst_overflow` when full.
    pub(crate) fn enqueue(&self, op: ListenerOp) -> bool {
        if CAP == 0 {
            self.lst_overflow.fetch_add(1, Relaxed);
            return false;
        }
        let mut pos = self.tail.load(Relaxed);
        loop {
            let slot = pos % CAP;
            let expected = (pos / CAP).wrapping_mul(2);
            let turn = self.lap[slot].load(Acquire);
            let diff = turn.wrapping_sub(expected) as isize;
            if diff == 0 {
                match self.tail.compare_exchange_weak(pos, pos.wrapping_add(1), Relaxed, Relaxed) {
                    Ok(_) => {
                        self.slots.set_at(slot, op);
                        self.lap[slot].store(expected.wrapping_add(1), Release);
                        self.queued.fetch_add(1, Relaxed);
                        return true;
                    }
                    Err(next) => pos = next,
                }
            } else if diff < 0 {
                self.lst_overflow.fetch_add(1, Relaxed);
                return false;
            } else {
                pos = self.tail.load(Relaxed);
            }
        }
    }

    /// Drain queued listener mutations in strict FIFO order into `out` on the step thread.
    pub(crate) fn drain(&self, out: &mut [ListenerOp]) -> usize {
        if CAP == 0 || out.is_empty() {
            return 0;
        }
        let mut count = 0usize;
        let mut pos = self.head.load(Relaxed);
        while count < out.len() {
            let slot = pos % CAP;
            let expected = (pos / CAP).wrapping_mul(2).wrapping_add(1);
            if self.lap[slot].load(Acquire) != expected {
                break;
            }
            out[count] = self.slots.at(slot);
            self.lap[slot].store(expected.wrapping_add(1), Release);
            pos = pos.wrapping_add(1);
            count += 1;
        }
        if count > 0 {
            self.head.store(pos, Relaxed);
            self.drained.fetch_add(count as u64, Relaxed);
        }
        count
    }

    /// Discard all unread entries when the bus is stopped and no producers are active.
    pub(crate) fn clear(&self) {
        self.head.store(0, Relaxed);
        self.tail.store(0, Relaxed);
        for slot in &self.lap {
            slot.store(0, Release);
        }
    }

    /// Total listener operations accepted by `enqueue`.
    pub(crate) fn queued(&self) -> u64 {
        self.queued.load(Relaxed)
    }

    /// Total listener operations drained by `drain`.
    pub(crate) fn drained(&self) -> u64 {
        self.drained.load(Relaxed)
    }

    /// Total fail-closed overflow rejections recorded by `enqueue`.
    pub(crate) fn lst_overflow(&self) -> u64 {
        self.lst_overflow.load(Relaxed)
    }
}
