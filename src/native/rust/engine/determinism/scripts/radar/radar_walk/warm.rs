//! Fetch up to sixteen upcoming lookups together. Never wait for a bucket.
//! Existing non-retired units resolved under their bucket lock are returned in `counts[3..]`,
//! while missing, retired, or contended entries stay 0 so the original maker handles them.
use x4::sync::X4Lock;
use x4::{Address, mem};

use super::x4_needs as layout;

/// Maximum searches started at once (matches C's `RWARM_BATCH`).
const BATCH: usize = 16;
/// Bound speculative work even in a very deep tree.
const LEVELS: usize = 96;
/// Byte offset of the resolved-unit slots inside `counts` (after warmed, levels, busy).
const RESOLVED_OFF: usize = 24;

/// The low eight bits of the full ID select the worker's lock and tree.
const fn bucket(id: u64) -> usize {
    (id & 255) as usize
}

/// One active bucket search. The critical section covers every node and unit read.
struct Search {
    /// Index into the caller's object slice.
    index: usize,
    /// Lookup key.
    id: u64,
    /// Held until the batch returns.
    lock: X4Lock,
    /// Current tree position, null once finished.
    node: Address,
    /// Matched unit address, validated after all tree walks finish so prefetches hide latency.
    unit: Address,
}

impl Drop for Search {
    /// Release this bucket after the batch has finished reading all its nodes and unit flags.
    fn drop(&mut self) {
        self.lock.leave();
    }
}

impl Search {
    /// Descend one level or prefetch the matching unit without stalling the batch loop.
    fn advance(&mut self, found: &mut i64) {
        let key = self.node.offset(layout::KEY).load_plain::<u64>();
        if self.id == key {
            let unit = self.node.offset(layout::UNIT).load_plain::<Address>();
            if !unit.is_null() {
                mem::prefetch(unit);
                mem::prefetch(unit.offset(64));
                mem::prefetch(unit.offset(128));
                self.unit = unit;
            }
            *found += 1;
            self.node = Address::new(0);
            return;
        }
        let side = if self.id < key { layout::LEFT } else { layout::RIGHT };
        self.node = self.node.offset(side).load_plain::<Address>();
        if !self.node.is_null() {
            mem::prefetch(self.node);
        }
    }
}

/// One batch under the worker's bucket locks. Return warmed, levels, busy and resolved unit pointers.
pub fn search(worker: Address, objects: Address, n: usize, counts: Address) {
    let take = n.min(BATCH);
    let mut ptrs = [Address::NULL; BATCH];
    for (i, slot) in ptrs[..take].iter_mut().enumerate() {
        let object = objects.offset(i * size_of::<usize>()).load_plain::<Address>();
        *slot = object;
        counts.offset(RESOLVED_OFF + i * size_of::<usize>()).store_plain::<usize>(0);
        if !object.is_null() {
            mem::prefetch(object);
            mem::prefetch(object.offset(layout::FLAGS));
        }
    }
    let mut searches = [const { None }; BATCH];
    let (mut found, mut levels, mut busy) = (0i64, 0i64, 0i64);
    for (i, slot) in searches.iter_mut().take(take).enumerate() {
        let object = ptrs[i];
        if object.is_null() || object.offset(layout::FLAGS).load_plain::<u32>() & layout::SKIP != 0 {
            continue;
        }
        let id = object.offset(layout::ID).load_plain::<u64>();
        let bucket = bucket(id);
        let lock = X4Lock::at(worker.offset(layout::LOCKS + bucket * layout::LOCK_STRIDE));
        if !lock.try_enter() {
            busy += 1;
            continue;
        }
        let root = worker.offset(layout::TREES + bucket * layout::TREE_STRIDE + layout::ROOT);
        let node = root.load_plain::<Address>();
        if node.is_null() {
            lock.leave();
            continue;
        }
        mem::prefetch(node);
        *slot = Some(Search { index: i, id, lock, node, unit: Address::NULL });
    }
    for _ in 0..LEVELS {
        let mut active = false;
        for item in searches.iter_mut().flatten() {
            if !item.node.is_null() {
                levels += 1;
                item.advance(&mut found);
                active |= !item.node.is_null();
            }
        }
        if !active {
            break;
        }
    }
    for item in searches.iter().flatten() {
        if !item.unit.is_null() && item.unit.offset(layout::RETIRED).load_plain::<u32>() == 0 {
            counts.offset(RESOLVED_OFF + item.index * size_of::<usize>()).store_plain(item.unit.value());
        }
    }
    drop(searches);
    counts.store_plain(found);
    counts.offset(8).store_plain(levels);
    counts.offset(16).store_plain(busy);
}

/// Aliases share the bucket but still use the complete ID for the tree search.
#[test]
fn high_identifier_bits_leave_the_bucket_unchanged() {
    assert_eq!(bucket(0), 0);
    assert_eq!(bucket(256), 0);
    assert_eq!(bucket(u64::MAX), 255);
    assert_eq!(bucket((1 << 48) + 17), bucket(17));
}
