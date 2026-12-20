//! Authoritative ID-keyed event schedule (Phase 1a of docs/PERFORMANCE-60HZ-PLAN.md).
//! Stores runtime IDs instead of raw source pointers, orders keys with bit-exact IEEE-754 encoding,
//! and drops freed entities in O(1) at delivery time through a generation-stamped open-addressed set.

/// Default runtime capacity of the static event schedule min-heap.
pub(crate) const CAP: usize = 16384;
/// IEEE-754 f64 sign bit mask used for order-preserving unsigned encoding.
const SIGN_BIT: u64 = 1u64 << 63;
/// Golden-ratio 64-bit Fibonacci hash multiplier for open-addressed dead-ID probing.
const FIB_MUL: u64 = 11_400_714_819_323_198_485;

/// Order-preserving IEEE-754 `f64` -> `u64` encoding: negative < -0.0 == +0.0 < positive < +inf < NaN.
/// Canonicalizes `-0.0` to `+0.0` and all NaN payloads to `u64::MAX` for cross-CPU bit-exact ordering.
pub(crate) fn encode_time(t: f64) -> u64 {
    if t.is_nan() {
        return u64::MAX;
    }
    let bits = if t == 0.0 { 0u64 } else { t.to_bits() };
    if bits & SIGN_BIT != 0 { !bits } else { bits ^ SIGN_BIT }
}

/// Inverse of `encode_time`, restoring canonical `f64` (`-0.0` becomes `+0.0`, `u64::MAX` becomes `f64::NAN`).
pub(crate) fn decode_time(encoded: u64) -> f64 {
    if encoded == u64::MAX {
        return f64::NAN;
    }
    if encoded & SIGN_BIT != 0 { f64::from_bits(encoded ^ SIGN_BIT) } else { f64::from_bits(!encoded) }
}

/// Canonical total-order key for scheduled events, bit-exact across CPUs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct EventKey {
    /// Order-preserving IEEE-754 encoding of the event due time.
    pub(crate) due_bits: u64,
    /// Target entity runtime ID (never a raw pointer).
    pub(crate) target_rid: u64,
    /// Event kind identifier.
    pub(crate) event_type: u32,
    /// Monotonic deterministic tie-breaker assigned when pushed into `Schedule`.
    pub(crate) seq: u32,
}

impl EventKey {
    /// Zero-initialized key sentinel for static `.bss` storage.
    pub(crate) const EMPTY: Self = Self { due_bits: 0, target_rid: 0, event_type: 0, seq: 0 };
}

/// One ID-keyed event record stored in the schedule and delivered to listeners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EventRecord {
    /// Canonical total-order delivery key.
    pub(crate) key: EventKey,
    /// Source entity runtime ID (never a raw pointer).
    pub(crate) source_rid: u64,
    /// Opaque event payload word (runtime ID or value, never a raw pointer).
    pub(crate) payload: u64,
    /// Per-source local sequence number used for deterministic worker-commit sorting.
    pub(crate) local_seq: u32,
    /// Auxiliary event flags.
    pub(crate) flags: u32,
}

impl EventRecord {
    /// Zero-initialized record sentinel for static `.bss` storage.
    pub(crate) const EMPTY: Self =
        Self { key: EventKey::EMPTY, source_rid: 0, payload: 0, local_seq: 0, flags: 0 };

    /// Build a new event record from its game due time, runtime IDs, type, local sequence, and payload.
    pub(crate) fn new(
        due_time: f64,
        source_rid: u64,
        target_rid: u64,
        event_type: u32,
        local_seq: u32,
        payload: u64,
    ) -> Self {
        Self {
            key: EventKey { due_bits: encode_time(due_time), target_rid, event_type, seq: 0 },
            source_rid,
            payload,
            local_seq,
            flags: 0,
        }
    }

    /// Decode the record's canonical due time back into an `f64`.
    pub(crate) fn due_time(&self) -> f64 {
        decode_time(self.key.due_bits)
    }

    /// True when two delivered records agree on due time, source/target IDs, event type, payload, and flags.
    pub(crate) fn matches_delivery(&self, other: &Self) -> bool {
        self.key.due_bits == other.key.due_bits
            && self.key.target_rid == other.key.target_rid
            && self.key.event_type == other.key.event_type
            && self.source_rid == other.source_rid
            && self.payload == other.payload
            && self.flags == other.flags
    }
}

/// Generation-stamped open-addressed set of dead entity runtime IDs with O(1) epoch clear.
#[derive(Clone, Copy)]
struct DeadSet<const N: usize> {
    /// Stored dead runtime IDs per hash slot.
    rids: [u64; N],
    /// Generation stamp per slot; matches `epoch` when occupied.
    gens: [u32; N],
    /// Active generation (0 before first insert so the table stays all-zeros in `.bss`).
    epoch: u32,
    /// Number of occupied slots in the active epoch.
    len: usize,
}

impl<const N: usize> DeadSet<N> {
    /// An empty zero-initialized dead-ID set.
    const fn new() -> Self {
        Self { rids: [0; N], gens: [0; N], epoch: 0, len: 0 }
    }

    /// Clear every entry in O(1) by advancing the epoch (full zero only on `u32::MAX` wrap).
    fn clear(&mut self) {
        self.len = 0;
        if self.epoch == 0 {
            return;
        }
        if self.epoch == u32::MAX {
            self.gens.fill(0);
            self.epoch = 1;
        } else {
            self.epoch += 1;
        }
    }

    /// True when the load factor reached 75% and compaction should reclaim dead slots.
    fn needs_compact(&self) -> bool {
        N > 0 && self.len.saturating_mul(4) >= N.saturating_mul(3)
    }

    /// Initial linear-probe slot for `rid`.
    fn slot_of(rid: u64) -> usize {
        ((rid.wrapping_mul(FIB_MUL)) >> 32) as usize % N
    }

    /// True when `rid` was marked dead in the current epoch.
    fn contains(&self, rid: u64) -> bool {
        if self.len == 0 || N == 0 || self.epoch == 0 {
            return false;
        }
        let start = Self::slot_of(rid);
        for step in 0..N {
            let idx = (start + step) % N;
            if self.gens[idx] != self.epoch {
                return false;
            }
            if self.rids[idx] == rid {
                return true;
            }
        }
        false
    }

    /// Insert `rid` into the active epoch; returns false only when the table is completely full.
    fn insert(&mut self, rid: u64) -> bool {
        if N == 0 {
            return false;
        }
        if self.epoch == 0 {
            self.epoch = 1;
        }
        let start = Self::slot_of(rid);
        for step in 0..N {
            let idx = (start + step) % N;
            if self.gens[idx] != self.epoch {
                self.rids[idx] = rid;
                self.gens[idx] = self.epoch;
                self.len += 1;
                return true;
            }
            if self.rids[idx] == rid {
                return true;
            }
        }
        false
    }
}

/// Authoritative ID-keyed binary min-heap event schedule with O(1) dead-entity filtering.
#[derive(Clone, Copy)]
pub(crate) struct Schedule<const N: usize> {
    /// Binary min-heap of pending event records ordered by `EventKey`.
    heap: [EventRecord; N],
    /// Number of active entries in `heap[..len]`.
    len: usize,
    /// Monotonic sequence counter assigned to each pushed event for strict key uniqueness.
    next_seq: u32,
    /// Generation-stamped dead runtime-ID set for O(1) freed-entity drop at delivery time.
    dead: DeadSet<N>,
    /// Total events accepted by `push`.
    posted: u64,
    /// Total events removed by `cancel_by_target_and_type`.
    cancelled: u64,
    /// Total live events delivered by `drain_due`.
    delivered: u64,
    /// Total due or compacted events dropped because source or target was marked dead.
    dead_dropped: u64,
    /// Total failed pushes or dead-set inserts due to capacity exhaustion (fail-closed).
    overflow: u64,
}

impl<const N: usize> Schedule<N> {
    /// An empty zero-initialized schedule suitable for static `.bss` or small stack tests.
    pub(crate) const fn new() -> Self {
        Self {
            heap: [EventRecord::EMPTY; N],
            len: 0,
            next_seq: 0,
            dead: DeadSet::new(),
            posted: 0,
            cancelled: 0,
            delivered: 0,
            dead_dropped: 0,
            overflow: 0,
        }
    }

    /// Drop all pending events and clear the dead-ID set without panicking.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.next_seq = 0;
        self.dead.clear();
    }

    /// Insert `rec` into the min-heap with a unique monotonic `seq`; fails closed on overflow.
    pub(crate) fn push(&mut self, mut rec: EventRecord) -> bool {
        if self.len >= N {
            self.overflow = self.overflow.wrapping_add(1);
            return false;
        }
        self.next_seq = self.next_seq.wrapping_add(1);
        rec.key.seq = self.next_seq;
        let idx = self.len;
        self.heap[idx] = rec;
        self.len += 1;
        self.sift_up(idx);
        self.posted = self.posted.wrapping_add(1);
        true
    }

    /// Remove every pending event matching `(target_rid, event_type)` and return the count removed.
    pub(crate) fn cancel_by_target_and_type(&mut self, target_rid: u64, event_type: u32) -> u32 {
        let mut write = 0usize;
        let mut removed = 0u32;
        for read in 0..self.len {
            let entry = self.heap[read];
            if entry.key.target_rid == target_rid && entry.key.event_type == event_type {
                removed = removed.wrapping_add(1);
            } else {
                if write != read {
                    self.heap[write] = entry;
                }
                write += 1;
            }
        }
        if removed > 0 {
            self.len = write;
            self.cancelled = self.cancelled.wrapping_add(u64::from(removed));
            self.heapify();
        }
        removed
    }

    /// Mark `rid` dead so any event from or to `rid` drops in O(1) at delivery time.
    /// Compacts dead entries out of the heap automatically if the dead-ID table reaches 75% load.
    pub(crate) fn mark_dead(&mut self, rid: u64) -> bool {
        if N == 0 {
            self.overflow = self.overflow.wrapping_add(1);
            return false;
        }
        if self.dead.needs_compact() {
            self.compact_dead();
        }
        if !self.dead.insert(rid) {
            self.overflow = self.overflow.wrapping_add(1);
            return false;
        }
        true
    }

    /// Drain all due live events (`due_time <= now`) in canonical `EventKey` order into `out`.
    /// Due events whose source or target was marked dead are dropped and counted in `dead_dropped`.
    pub(crate) fn drain_due(&mut self, now: f64, out: &mut [EventRecord]) -> usize {
        let now_bits = encode_time(now);
        let mut written = 0usize;
        while self.len > 0 && self.heap[0].key.due_bits <= now_bits {
            if self.is_dead_record(&self.heap[0]) {
                let _ = self.pop_min();
                self.dead_dropped = self.dead_dropped.wrapping_add(1);
                continue;
            }
            if written >= out.len() {
                break;
            }
            if let Some(rec) = self.pop_min() {
                out[written] = rec;
                written += 1;
                self.delivered = self.delivered.wrapping_add(1);
            }
        }
        written
    }

    /// True when `rid` is currently recorded in the dead-ID set.
    pub(crate) fn is_dead(&self, rid: u64) -> bool {
        self.dead.contains(rid)
    }

    /// Number of pending entries currently stored in the heap.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// True when no pending entries remain in the heap.
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Total events accepted by `push`.
    pub(crate) fn posted(&self) -> u64 {
        self.posted
    }

    /// Total events removed by `cancel_by_target_and_type`.
    pub(crate) fn cancelled(&self) -> u64 {
        self.cancelled
    }

    /// Total live events delivered by `drain_due`.
    pub(crate) fn delivered(&self) -> u64 {
        self.delivered
    }

    /// Total events dropped because their source or target was marked dead.
    pub(crate) fn dead_dropped(&self) -> u64 {
        self.dead_dropped
    }

    /// Total fail-closed overflow rejections.
    pub(crate) fn overflow(&self) -> u64 {
        self.overflow
    }

    /// True when either the source or target of `rec` is marked dead.
    fn is_dead_record(&self, rec: &EventRecord) -> bool {
        self.dead.contains(rec.source_rid) || self.dead.contains(rec.key.target_rid)
    }

    /// Sweep dead entries out of the heap, restore heap order, and advance the dead-set epoch.
    fn compact_dead(&mut self) {
        let mut write = 0usize;
        let mut dropped = 0u64;
        for read in 0..self.len {
            let entry = self.heap[read];
            if self.is_dead_record(&entry) {
                dropped = dropped.wrapping_add(1);
            } else {
                if write != read {
                    self.heap[write] = entry;
                }
                write += 1;
            }
        }
        if dropped > 0 {
            self.len = write;
            self.dead_dropped = self.dead_dropped.wrapping_add(dropped);
            self.heapify();
        }
        self.dead.clear();
    }

    /// Extract and return the minimum-key record from the heap.
    fn pop_min(&mut self) -> Option<EventRecord> {
        if self.len == 0 {
            return None;
        }
        let min = self.heap[0];
        self.len -= 1;
        if self.len > 0 {
            self.heap[0] = self.heap[self.len];
            self.sift_down(0);
        }
        Some(min)
    }

    /// Restore the min-heap invariant across `heap[..len]` in O(len) using Floyd's method.
    fn heapify(&mut self) {
        if self.len < 2 {
            return;
        }
        for i in (0..self.len / 2).rev() {
            self.sift_down(i);
        }
    }

    /// Move the element at `idx` upward until the min-heap property holds.
    fn sift_up(&mut self, mut idx: usize) {
        while idx > 0 {
            let parent = (idx - 1) / 2;
            if self.heap[idx].key < self.heap[parent].key {
                self.heap.swap(idx, parent);
                idx = parent;
            } else {
                break;
            }
        }
    }

    /// Move the element at `idx` downward until the min-heap property holds.
    fn sift_down(&mut self, mut idx: usize) {
        loop {
            let left = idx * 2 + 1;
            if left >= self.len {
                break;
            }
            let right = left + 1;
            let mut smallest = left;
            if right < self.len && self.heap[right].key < self.heap[left].key {
                smallest = right;
            }
            if self.heap[smallest].key < self.heap[idx].key {
                self.heap.swap(idx, smallest);
                idx = smallest;
            } else {
                break;
            }
        }
    }
}
