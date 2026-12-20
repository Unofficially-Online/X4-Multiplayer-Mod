//! Lock-free 3-slot triple-buffered presentation mailbox (`TripleMailbox<FrameDesc>`).
//! The simulation producer publishes completed step frames without ever blocking on GPU/swapchain,
//! while the presentation consumer always acquires the newest intact frame with zero tearing.

use core::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::Cell;

/// Sliding window size (samples) for exact p50/p95/p99 latency calculation without heap allocation.
pub const LATENCY_WINDOW: usize = 64;

/// Bit mask selecting the 2-bit slot index (`0`, `1`, or `2`) inside `TripleMailbox::shared`.
const SLOT_MASK: u8 = 0x03;
/// Flag bit inside `TripleMailbox::shared` indicating the mailbox holds an unread frame.
const DIRTY_BIT: u8 = 0x04;

/// Completed simulation step frame handed from `MoveWorker` to the Vulkan presentation thread.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameDesc {
    /// Monotonic published frame sequence number.
    pub seq: u64,
    /// Simulation tick represented by this frame.
    pub tick: u64,
    /// Exact simulation timestamp in nanoseconds.
    pub sim_time_ns: u64,
    /// Producer publish timestamp in nanoseconds for end-to-end present latency telemetry.
    pub publish_ns: u64,
    /// Number of visible entities captured in the frame pose snapshot.
    pub entity_count: u32,
    /// Frame status flags (e.g. camera cut, sector transition).
    pub flags: u32,
    /// Canonical scene pose digest for tear-free verification.
    pub digest: u64,
}

impl FrameDesc {
    /// Zero-initialized empty frame descriptor for static `.bss` storage.
    pub const EMPTY: Self =
        Self { seq: 0, tick: 0, sim_time_ns: 0, publish_ns: 0, entity_count: 0, flags: 0, digest: 0 };
}

/// Immediate outcome of one wait-free producer publish into `TripleMailbox`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublishOutcome {
    /// True when an older unconsumed mailbox frame was superseded (counted as `dropped_frames`).
    pub superseded_older: bool,
    /// True when publishing avoided blocking on a busy GPU or unconsumed swapchain slot.
    pub stall_avoided: bool,
}

/// Snapshot of `TripleMailbox` counters and p99 latency telemetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailboxStats {
    /// Cumulative frames published by the simulation thread.
    pub published_frames: u64,
    /// Cumulative frames consumed by the presentation thread.
    pub consumed_frames: u64,
    /// Cumulative older unread frames superseded by fresher simulation frames.
    pub dropped_frames: u64,
    /// Cumulative `MoveWorker` stalls avoided because the mailbox never blocks on GPU present.
    pub gpu_stall_avoided: u64,
    /// Current 99th-percentile frame age / present latency in microseconds.
    pub p99_us: u64,
}

/// Zero-alloc circular latency sample window computing exact integer percentiles on stack copies.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct LatencyRing<const N: usize = LATENCY_WINDOW> {
    /// Circular buffer of latency samples in microseconds.
    samples: [u64; N],
    /// Next circular write index.
    cursor: usize,
    /// Number of valid samples stored (`0..=N`).
    count: usize,
    /// Integer EWMA (`alpha = 1/4`) in microseconds.
    ewma_us: u64,
}

impl<const N: usize> LatencyRing<N> {
    /// Const-initialize an empty latency ring.
    pub const fn new() -> Self {
        Self { samples: [0; N], cursor: 0, count: 0, ewma_us: 0 }
    }

    /// Reset all samples and EWMA state to zero.
    pub fn reset(&mut self) {
        self.samples = [0; N];
        self.cursor = 0;
        self.count = 0;
        self.ewma_us = 0;
    }

    /// Push one latency observation in microseconds and update the integer EWMA.
    pub fn push(&mut self, us: u64) {
        if N == 0 {
            return;
        }
        self.samples[self.cursor] = us;
        self.cursor = (self.cursor + 1) % N;
        if self.count < N {
            self.count += 1;
        }
        if self.count == 1 {
            self.ewma_us = us;
        } else {
            // Exact integer EWMA: (3 * prev + us + 2) / 4.
            self.ewma_us = (self.ewma_us.saturating_mul(3).saturating_add(us).saturating_add(2)) / 4;
        }
    }

    /// Return the number of samples currently in the window.
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Return true when no samples have been recorded yet.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Return the smoothed integer EWMA in microseconds.
    pub const fn ewma_us(&self) -> u64 {
        self.ewma_us
    }

    /// Compute the exact `pct`-th percentile (`1..=100`) in microseconds using a zero-alloc stack sort.
    pub fn percentile_us(&self, pct: u32) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let mut sorted = [0u64; N];
        let n = self.count;
        sorted[..n].copy_from_slice(&self.samples[..n]);
        sort_u64_asc(&mut sorted[..n]);
        let clamped = pct.clamp(1, 100) as usize;
        let rank = (n.saturating_mul(clamped)).div_ceil(100);
        let idx = rank.saturating_sub(1).min(n - 1);
        sorted[idx]
    }

    /// Return the exact median (`p50`) latency in microseconds.
    pub fn p50_us(&self) -> u64 {
        self.percentile_us(50)
    }

    /// Return the exact 99th-percentile (`p99`) latency in microseconds.
    pub fn p99_us(&self) -> u64 {
        self.percentile_us(99)
    }
}

impl<const N: usize> Default for LatencyRing<N> {
    /// Default empty latency ring.
    fn default() -> Self {
        Self::new()
    }
}

/// In-place zero-alloc insertion sort of a small `u64` slice (optimal for `N <= 128`).
fn sort_u64_asc(slice: &mut [u64]) {
    let mut i = 1usize;
    while i < slice.len() {
        let key = slice[i];
        let mut j = i;
        while j > 0 && slice[j - 1] > key {
            slice[j] = slice[j - 1];
            j -= 1;
        }
        slice[j] = key;
        i += 1;
    }
}

/// Lock-free wait-free 3-slot triple-buffer mailbox with strict disjoint slot ownership `{0, 1, 2}`.
#[repr(C)]
pub struct TripleMailbox<T: Copy = FrameDesc> {
    /// Three disjoint frame slots; at every instant producer, mailbox, and consumer own distinct indices.
    slots: [Cell<T>; 3],
    /// Slot index exclusively owned by the simulation producer (`0`, `1`, or `2`).
    producer_idx: Cell<u8>,
    /// Packed atomic `(DIRTY_BIT | mailbox_idx)` exchanged via `swap(AcqRel)`.
    shared: AtomicU8,
    /// Slot index exclusively owned by the presentation consumer (`0`, `1`, or `2`).
    consumer_idx: Cell<u8>,
    /// Advisory flag set by the presenter while inside a blocking Vulkan acquire/present call.
    gpu_busy: AtomicBool,
    /// Cumulative frames published by the simulation thread.
    published_frames: AtomicU64,
    /// Cumulative frames consumed by the presentation thread.
    consumed_frames: AtomicU64,
    /// Cumulative unread mailbox frames overwritten by fresher simulation frames.
    dropped_frames: AtomicU64,
    /// Cumulative `MoveWorker` stalls avoided via wait-free triple-buffer handoff.
    gpu_stall_avoided: AtomicU64,
    /// Consumer-side sliding latency ring.
    latency: Cell<[LatencyRing<LATENCY_WINDOW>; 1]>,
    /// Cached latest p99 latency in microseconds for lock-free telemetry reads.
    last_p99_us: AtomicU64,
}

impl<T: Copy> TripleMailbox<T> {
    /// Const-initialize a triple-buffered mailbox with disjoint indices `(prod=0, shared=1, cons=2)`.
    pub const fn new(init: T) -> Self {
        Self {
            slots: [Cell::new(init), Cell::new(init), Cell::new(init)],
            producer_idx: Cell::new(0),
            shared: AtomicU8::new(1),
            consumer_idx: Cell::new(2),
            gpu_busy: AtomicBool::new(false),
            published_frames: AtomicU64::new(0),
            consumed_frames: AtomicU64::new(0),
            dropped_frames: AtomicU64::new(0),
            gpu_stall_avoided: AtomicU64::new(0),
            latency: Cell::new([LatencyRing::new()]),
            last_p99_us: AtomicU64::new(0),
        }
    }

    /// Reset all slots, ownership indices, latency ring, and counters.
    pub fn reset(&self, init: T) {
        for slot in &self.slots {
            slot.set(init);
        }
        self.producer_idx.set(0);
        self.shared.store(1, Release);
        self.consumer_idx.set(2);
        self.gpu_busy.store(false, Release);
        self.published_frames.store(0, Relaxed);
        self.consumed_frames.store(0, Relaxed);
        self.dropped_frames.store(0, Relaxed);
        self.gpu_stall_avoided.store(0, Relaxed);
        self.latency.with_mut(|l| l[0].reset());
        self.last_p99_us.store(0, Relaxed);
    }

    /// Mark whether the GPU/swapchain thread is currently busy inside a blocking present/acquire call.
    pub fn set_gpu_busy(&self, busy: bool) {
        self.gpu_busy.store(busy, Release);
    }

    /// Return true when the presentation thread has marked the GPU busy.
    pub fn is_gpu_busy(&self) -> bool {
        self.gpu_busy.load(Acquire)
    }

    /// Wait-free O(1) simulation publish: writes into producer's private slot and swaps into the mailbox.
    /// Never blocks on GPU/swapchain; counts `dropped_frames` and `gpu_stall_avoided` on supersede/busy.
    pub fn publish(&self, frame: T) -> PublishOutcome {
        let p_idx = self.producer_idx.get() & SLOT_MASK;
        self.slots[p_idx as usize].set(frame);
        let prev = self.shared.swap(p_idx | DIRTY_BIT, AcqRel);
        self.producer_idx.set(prev & SLOT_MASK);

        self.published_frames.fetch_add(1, Relaxed);
        let superseded_older = (prev & DIRTY_BIT) != 0;
        let gpu_busy = self.gpu_busy.load(Acquire);
        if superseded_older {
            self.dropped_frames.fetch_add(1, Relaxed);
        }
        let stall_avoided = superseded_older || gpu_busy;
        if stall_avoided {
            self.gpu_stall_avoided.fetch_add(1, Relaxed);
        }
        PublishOutcome { superseded_older, stall_avoided }
    }

    /// Wait-free O(1) presentation consume: atomically claims the newest frame if dirty, zero tearing.
    pub fn consume_latest(&self) -> Option<T> {
        let cur = self.shared.load(Acquire);
        if (cur & DIRTY_BIT) == 0 {
            return None;
        }
        let c_idx = self.consumer_idx.get() & SLOT_MASK;
        let prev = self.shared.swap(c_idx, AcqRel);
        let claimed = prev & SLOT_MASK;
        self.consumer_idx.set(claimed);
        self.consumed_frames.fetch_add(1, Relaxed);
        Some(self.slots[claimed as usize].get())
    }

    /// Consume the latest frame and record its latency sample `latency_us` into the p99 tracker.
    pub fn consume_latest_timed(&self, latency_us: u64) -> Option<T> {
        let frame = self.consume_latest()?;
        let _ = self.record_latency_us(latency_us);
        Some(frame)
    }

    /// Record a presentation latency sample in microseconds and return the updated `p99_us`.
    pub fn record_latency_us(&self, latency_us: u64) -> u64 {
        let p99 = self.latency.with_mut(|l| {
            l[0].push(latency_us);
            l[0].p99_us()
        });
        self.last_p99_us.store(p99, Relaxed);
        p99
    }

    /// Return the frame currently owned by the presentation consumer without mutating mailbox state.
    pub fn current_consumer_frame(&self) -> T {
        let c_idx = self.consumer_idx.get() & SLOT_MASK;
        self.slots[c_idx as usize].get()
    }

    /// Return the three active slot ownership indices `(producer, mailbox, consumer)` for invariant checks.
    pub fn slot_indices(&self) -> (u8, u8, u8) {
        (
            self.producer_idx.get() & SLOT_MASK,
            self.shared.load(Acquire) & SLOT_MASK,
            self.consumer_idx.get() & SLOT_MASK,
        )
    }

    /// Return a snapshot of all mailbox counters and the latest `p99_us`.
    pub fn stats(&self) -> MailboxStats {
        MailboxStats {
            published_frames: self.published_frames.load(Relaxed),
            consumed_frames: self.consumed_frames.load(Relaxed),
            dropped_frames: self.dropped_frames.load(Relaxed),
            gpu_stall_avoided: self.gpu_stall_avoided.load(Relaxed),
            p99_us: self.last_p99_us.load(Relaxed),
        }
    }
}
