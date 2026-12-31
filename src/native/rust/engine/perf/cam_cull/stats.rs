//! Cache-line-isolated per-thread counters for `perf::cam_cull`, rolled up once per step.
//!
//! Each OS thread claims one `#[repr(align(64))]` slot keyed by `x4::os::thread_id()` (`gs:[0x48]`) and
//! increments its own counters with plain `Relaxed` load/store (zero `lock xadd` and zero cross-core
//! cache-line bouncing on hot camera-walk calls). `roll_up()` sums all slots into `TOTALS` once per step
//! on the frame thread.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst},
};

use x4::os;

/// Maximum distinct OS threads with dedicated cache-line slots (power of two).
const MAX_THREADS: usize = 32;
/// Number of tracked per-thread metrics.
const METRIC_COUNT: usize = 23;

/// Per-thread counter identifiers.
#[derive(Clone, Copy)]
#[repr(usize)]
pub(super) enum Metric {
    /// Parent-change invalidations delivered through `perf::parent_door`.
    Invals = 0,
    /// `0x7ff7f0` calls.
    StCalls = 1,
    /// `0x7ff7f0` cache hits.
    StHits = 2,
    /// `0x7ff7f0` compare/spot mismatches.
    StDiffs = 3,
    /// `0x842420` calls.
    ZnCalls = 4,
    /// `0x842420` cache hits.
    ZnHits = 5,
    /// `0x842420` compare/spot mismatches.
    ZnDiffs = 6,
    /// `0x7d4ab0` + `0x4d50f0` calls.
    WpCalls = 7,
    /// `0x7d4ab0` + `0x4d50f0` cache hits.
    WpHits = 8,
    /// `0x7d4ab0` + `0x4d50f0` compare/spot mismatches.
    WpDiffs = 9,
    /// `0x751dc9` calls.
    EfCalls = 10,
    /// `0x751dc9` cache hits.
    EfHits = 11,
    /// `0x751dc9` empty fast skips.
    EfSkips = 12,
    /// `0x751dc9` compare/spot mismatches.
    EfDiffs = 13,
    /// `0x80e440` calls.
    DkCalls = 14,
    /// `0x80e440` cache hits.
    DkHits = 15,
    /// `0x80e440` compare/spot mismatches.
    DkDiffs = 16,
    /// `0x8688b0` calls.
    BmCalls = 17,
    /// `0x8688b0` cache hits.
    BmHits = 18,
    /// `0x8688b0` empty fast skips.
    BmSkips = 19,
    /// `0x8688b0` compare/spot mismatches.
    BmDiffs = 20,
    /// Walks of a list during which the parent's children changed.
    Late = 21,
    /// Children passed over because they left their parent during the walk.
    Gone = 22,
}

/// One OS thread's dedicated cache-line-aligned counter and reader-mark block.
#[repr(align(64))]
struct ThreadSlot {
    /// Owning OS thread ID (`0` = unclaimed).
    tid: AtomicU32,
    /// Active nested calls inside any cache table on this thread (`> 0` blocks table reclamation).
    depth: AtomicU32,
    /// Monotonic per-thread counters (written only by the owning thread).
    counts: [AtomicU64; METRIC_COUNT],
}

impl ThreadSlot {
    /// Empty slot for static initialization.
    const fn new() -> Self {
        Self {
            tid: AtomicU32::new(0),
            depth: AtomicU32::new(0),
            counts: [const { AtomicU64::new(0) }; METRIC_COUNT],
        }
    }
}

/// Dedicated slots for up to 32 OS threads.
static THREADS: [ThreadSlot; MAX_THREADS] = [const { ThreadSlot::new() }; MAX_THREADS];
/// Active nested depth for any overflow thread beyond `MAX_THREADS`.
static OVERFLOW_DEPTH: AtomicU32 = AtomicU32::new(0);
/// Fallback counters if more than 32 distinct OS threads ever touch `cam_cull`.
static OVERFLOW: [AtomicU64; METRIC_COUNT] = [const { AtomicU64::new(0) }; METRIC_COUNT];
/// Rolled-up totals computed once per step on the frame thread.
static TOTALS: [AtomicU64; METRIC_COUNT] = [const { AtomicU64::new(0) }; METRIC_COUNT];

/// Locate or claim the calling thread's dedicated slot index.
#[inline(always)]
fn thread_slot() -> Option<usize> {
    let tid = os::thread_id();
    if tid == 0 {
        return None;
    }
    let start = ((tid as usize).wrapping_mul(0x9e37_79b1) >> 27) & (MAX_THREADS - 1);
    for probe in 0..MAX_THREADS {
        let idx = (start + probe) & (MAX_THREADS - 1);
        let cur = THREADS[idx].tid.load(Relaxed);
        if cur == tid {
            return Some(idx);
        }
        if cur == 0 && THREADS[idx].tid.compare_exchange(0, tid, AcqRel, Relaxed).is_ok() {
            return Some(idx);
        }
    }
    None
}

/// Increment `metric` on the calling thread's own cache line and return the previous value.
#[inline(always)]
pub(super) fn inc(metric: Metric) -> u64 {
    let m = metric as usize;
    if let Some(idx) = thread_slot() {
        let cell = &THREADS[idx].counts[m];
        let prev = cell.load(Relaxed);
        cell.store(prev.wrapping_add(1), Relaxed);
        prev
    } else {
        OVERFLOW[m].fetch_add(1, Relaxed)
    }
}

/// Sum all per-thread counters into `TOTALS` (called once per step on the frame thread).
pub(super) fn roll_up() {
    for (m, total) in TOTALS.iter().enumerate() {
        let mut sum = OVERFLOW[m].load(Relaxed);
        for slot in &THREADS {
            if slot.tid.load(Relaxed) != 0 {
                sum = sum.wrapping_add(slot.counts[m].load(Relaxed));
            }
        }
        total.store(sum, Relaxed);
    }
}

/// Read the latest rolled-up total for `metric`.
#[inline(always)]
pub(super) fn total(metric: Metric) -> u64 {
    TOTALS[metric as usize].load(Relaxed)
}

/// RAII reader mark on the calling thread's own cache line, preventing concurrent table sweeps from
/// freeing or zeroing entries while this thread reads, builds, or invalidates a cache table.
pub(super) struct TableGuard {
    /// Dedicated slot index (`None` if overflow thread).
    slot: Option<usize>,
}

impl Drop for TableGuard {
    #[inline(always)]
    fn drop(&mut self) {
        if let Some(idx) = self.slot {
            let cur = THREADS[idx].depth.load(Relaxed);
            let order = if cur <= 1 { Release } else { Relaxed };
            THREADS[idx].depth.store(cur.saturating_sub(1), order);
        } else {
            OVERFLOW_DEPTH.fetch_sub(1, Release);
        }
    }
}

/// Mark the calling thread active inside a cache table with `SeqCst` store-before-load ordering against
/// `table.draining` so a concurrent sweeper never frees or zeroes a slot under this thread.
#[inline(always)]
pub(super) fn enter_table() -> TableGuard {
    let slot = thread_slot();
    if let Some(idx) = slot {
        let prev = THREADS[idx].depth.load(Relaxed);
        let order = if prev == 0 { SeqCst } else { Relaxed };
        THREADS[idx].depth.store(prev.wrapping_add(1), order);
    } else {
        OVERFLOW_DEPTH.fetch_add(1, SeqCst);
    }
    TableGuard { slot }
}

/// True if any thread currently holds a `TableGuard` (checked after setting `table.draining = true` with
/// `SeqCst`).
pub(super) fn any_active() -> bool {
    OVERFLOW_DEPTH.load(SeqCst) != 0
        || THREADS.iter().any(|s| s.tid.load(Acquire) != 0 && s.depth.load(SeqCst) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Per-thread increments roll up cleanly into `TOTALS`.
    #[test]
    fn per_thread_inc_rolls_up_into_totals() {
        roll_up();
        let before = total(Metric::StCalls);
        let s0 = inc(Metric::StCalls);
        let s1 = inc(Metric::StCalls);
        assert_eq!(s1, s0.wrapping_add(1));
        roll_up();
        assert_eq!(total(Metric::StCalls), before + 2);
    }
}
