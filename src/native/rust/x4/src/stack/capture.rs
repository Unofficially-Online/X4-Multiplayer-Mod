//! Capture at the ABI entry so a walk of one frame reaches the exact caller, including in debug builds.
use core::ptr;
use core::sync::atomic::{AtomicI64, AtomicPtr, AtomicU32, AtomicU64, Ordering, fence};

use crate::guard::FrameWalk;
use crate::{Ptr, ThreadLocal, os};

use super::runtime::{Runtime, increment, x4uw_unwind_frame_hash};
use super::walk::{DEPTH, walk};

/// Number of single-writer counter shards before falling back to the shared overflow shard.
const SHARDS: usize = 128;
/// Shadow-verify cadence in fast mode (1 in 4096 captures per thread).
const VERIFY_MASK: u64 = 4095;

/// Cache-line-isolated per-thread walk counters; eliminates 4 cross-die SeqCst LOCK XADDs per walk.
#[repr(align(64))]
struct Shard {
    captures: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
    cycles: AtomicU64,
}

impl Shard {
    const fn new() -> Self {
        Self {
            captures: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            cycles: AtomicU64::new(0),
        }
    }
}

static WRITER: ThreadLocal<u32> = ThreadLocal::new(0);
static NEXT_WRITER: AtomicU32 = AtomicU32::new(0);
static COUNTS: [Shard; SHARDS + 1] = [const { Shard::new() }; SHARDS + 1];

static TARGET_CAPTURES: AtomicPtr<AtomicI64> = AtomicPtr::new(ptr::null_mut());
static TARGET_HITS: AtomicPtr<AtomicI64> = AtomicPtr::new(ptr::null_mut());
static TARGET_MISSES: AtomicPtr<AtomicI64> = AtomicPtr::new(ptr::null_mut());
static TARGET_CYCLES: AtomicPtr<AtomicI64> = AtomicPtr::new(ptr::null_mut());

static SEEN_CAPTURES: AtomicU64 = AtomicU64::new(0);
static SEEN_HITS: AtomicU64 = AtomicU64::new(0);
static SEEN_MISSES: AtomicU64 = AtomicU64::new(0);
static SEEN_CYCLES: AtomicU64 = AtomicU64::new(0);

/// Record the permanent C counter addresses once so `unwind_counter()` can flush shard deltas.
#[inline]
fn bind_targets(state: &Runtime) {
    if TARGET_CAPTURES.load(Ordering::Relaxed).is_null() {
        TARGET_HITS.store(ptr::from_ref(state.hits).cast_mut(), Ordering::Relaxed);
        TARGET_MISSES.store(ptr::from_ref(state.misses).cast_mut(), Ordering::Relaxed);
        TARGET_CYCLES.store(ptr::from_ref(state.cycles).cast_mut(), Ordering::Relaxed);
        TARGET_CAPTURES.store(ptr::from_ref(state.captures).cast_mut(), Ordering::Release);
    }
}

/// Add a single-writer delta to an isolated shard (plain Relaxed load+store), or atomic add on overflow.
#[inline(always)]
fn add_shard(cell: &AtomicU64, exclusive: bool, delta: u64) -> u64 {
    if exclusive {
        let next = cell.load(Ordering::Relaxed).wrapping_add(delta);
        cell.store(next, Ordering::Relaxed);
        next
    } else {
        cell.fetch_add(delta, Ordering::Relaxed).wrapping_add(delta)
    }
}

/// Claim this thread's shard index (1..=SHARDS exclusive, SHARDS+1 shared overflow).
#[inline]
fn thread_shard() -> (usize, bool) {
    let mut id = WRITER.get();
    if id == 0 {
        id = NEXT_WRITER.fetch_add(1, Ordering::Relaxed).min(SHARDS as u32) + 1;
        WRITER.set(id);
    }
    ((id - 1) as usize, (id as usize) <= SHARDS)
}

/// Fold monotonic per-thread shard totals into the C-visible counters (called on status snapshots).
fn flush_shards() {
    let cap_ptr = TARGET_CAPTURES.load(Ordering::Acquire);
    if cap_ptr.is_null() {
        return;
    }
    let (mut captures, mut hits, mut misses, mut cycles) = (0u64, 0u64, 0u64, 0u64);
    for shard in &COUNTS {
        captures = captures.wrapping_add(shard.captures.load(Ordering::Relaxed));
        hits = hits.wrapping_add(shard.hits.load(Ordering::Relaxed));
        misses = misses.wrapping_add(shard.misses.load(Ordering::Relaxed));
        cycles = cycles.wrapping_add(shard.cycles.load(Ordering::Relaxed));
    }
    let fold = |target: *mut AtomicI64, seen: &AtomicU64, total: u64| {
        if !target.is_null() {
            let delta = total.saturating_sub(seen.fetch_max(total, Ordering::Relaxed));
            if delta != 0 {
                // SAFETY: `target` points to a `&'static AtomicI64` bound from `Runtime`.
                unsafe { (*target).fetch_add(delta as i64, Ordering::Relaxed) };
            }
        }
    };
    fold(cap_ptr, &SEEN_CAPTURES, captures);
    fold(TARGET_HITS.load(Ordering::Relaxed), &SEEN_HITS, hits);
    fold(TARGET_MISSES.load(Ordering::Relaxed), &SEEN_MISSES, misses);
    fold(TARGET_CYCLES.load(Ordering::Relaxed), &SEEN_CYCLES, cycles);
}

/// The status reader samples the counter before it asks for the frequency; flush per-thread shards first.
#[unsafe(no_mangle)]
extern "C" fn unwind_counter() -> i64 {
    flush_shards();
    os::performance_counter()
}

/// The counter's rate in ticks per second.
#[unsafe(no_mangle)]
extern "C" fn unwind_frequency() -> i64 {
    os::performance_frequency()
}

/// Record the first counter sample once, publishing both values together.
fn start_clock(state: &Runtime, started: u64) {
    if state.clock_state.load(Ordering::Relaxed) == 0
        && state.clock_state.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    {
        // SAFETY: we own the one initialization, writing the original C clock fields before publication.
        unsafe {
            os::QueryPerformanceCounter(state.first_counter);
            state.first_cycles.write(started);
        }
        fence(Ordering::SeqCst);
        state.clock_state.swap(2, Ordering::SeqCst);
    }
}

/// Compare both walks from the same context. For a short request the complete walk wins on disagreement.
fn compare(
    state: &Runtime,
    context: &mut FrameWalk,
    skip: u32,
    capacity: u32,
    frames: *mut Ptr,
) -> (u16, i32, i32) {
    let mut again = context.clone();
    let mut full = [ptr::null_mut(); DEPTH as usize];
    let (n, hits, misses) = walk(state, context, skip, capacity, frames, true, false);
    let (m, _, _) = walk(state, &mut again, skip, capacity.min(DEPTH), full.as_mut_ptr(), false, true);
    increment(state.verified);
    if capacity > DEPTH {
        return (n, hits, misses);
    }
    // SAFETY: both lengths fit the caller's buffer. A zero-length request can have a null output.
    let equal = n == m
        && (n == 0 || unsafe { core::slice::from_raw_parts(frames, n as usize) == &full[..m as usize] });
    if equal {
        return (n, hits, misses);
    }
    increment(state.failures);
    state.mode.swap(0, Ordering::SeqCst);
    if m != 0 {
        // SAFETY: the private second walk holds m initialized pointers and cannot overlap the output.
        unsafe { ptr::copy_nonoverlapping(full.as_ptr(), frames, m as usize) };
    }
    (m, hits, misses)
}

/// Sample the caller before the clock and count. Mode two always compares (updating shared counters
/// immediately for tests), mode one shards all four counters per thread and compares every 4096th capture.
#[unsafe(no_mangle)]
#[inline(never)]
extern "C" fn x4b5_capture(
    skip: u32,
    capacity: u32,
    frames: *mut Ptr,
    hash: *mut u32,
    state: &Runtime,
) -> u16 {
    let mut context = FrameWalk::here();
    let started = os::timestamp_counter();
    start_clock(state, started);
    let capacity = capacity.min(0xfffe);
    let mode = state.mode.load(Ordering::Relaxed);
    if mode == 1 {
        bind_targets(state);
        let (idx, exclusive) = thread_shard();
        let shard = &COUNTS[idx];
        let count = add_shard(&shard.captures, exclusive, 1);
        let (n, hits, misses) = if count & VERIFY_MASK == 0 {
            compare(state, &mut context, skip, capacity, frames)
        } else {
            walk(state, &mut context, skip, capacity, frames, true, false)
        };
        if hits != 0 {
            add_shard(&shard.hits, exclusive, hits as u64);
        }
        if misses != 0 {
            add_shard(&shard.misses, exclusive, misses as u64);
        }
        if !hash.is_null() {
            // SAFETY: the caller supplied the output word and the walk has filled the first n slots.
            unsafe { hash.write(x4uw_unwind_frame_hash(frames, n)) };
        }
        add_shard(&shard.cycles, exclusive, os::timestamp_counter().wrapping_sub(started));
        return n;
    }
    let _count = increment(state.captures);
    let (n, hits, misses) = if mode != 0 {
        compare(state, &mut context, skip, capacity, frames)
    } else {
        walk(state, &mut context, skip, capacity, frames, false, false)
    };
    if hits != 0 {
        state.hits.fetch_add(hits.into(), Ordering::SeqCst);
    }
    if misses != 0 {
        state.misses.fetch_add(misses.into(), Ordering::SeqCst);
    }
    if !hash.is_null() {
        // SAFETY: the caller supplied the output word and the walk has filled the first n slots.
        unsafe { hash.write(x4uw_unwind_frame_hash(frames, n)) };
    }
    state.cycles.fetch_add(os::timestamp_counter().wrapping_sub(started) as i64, Ordering::SeqCst);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_mask_is_one_in_4096_and_shard_is_cacheline_aligned() {
        assert_eq!(VERIFY_MASK, 4095);
        assert_eq!(align_of::<Shard>(), 64);
        assert!(size_of::<Shard>() <= 64);
    }
}
