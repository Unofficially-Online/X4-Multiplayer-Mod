//! The octree lock protects the snapshot table and its queue. Clear runs at arm.
use x4::c::Word;
use x4::crt::CBlock;

use super::c_api as c;
use super::types::{EMPTY, NOCT_FRESH, NOCT_SNAPS, PENDING, Part, Snapshot};
use crate::perf::octree_store;

/// The snapshot hash table always has a power-of-two capacity.
const MASK: usize = NOCT_SNAPS - 1;

/// The high bits of the wrapping product select the first bucket.
fn home(key: u64) -> usize {
    (key.wrapping_mul(0xc2b2_ae3d_27d4_eb4f) >> 48) as usize & MASK
}

/// Return the first matching entry, stopping at a hole.
fn index_of(key: u64) -> Option<usize> {
    let start = home(key);
    for step in 0..NOCT_SNAPS {
        let index = (start + step) & MASK;
        let item = c::entry(&c::snapshots, index).get();
        if item.state == EMPTY {
            break;
        }
        if item.key == key {
            return Some(index);
        }
    }
    None
}

/// Expose the original table entry to the caller while it holds the lock.
pub fn find(key: u64) -> Option<Word<Snapshot>> {
    index_of(key).map(|index| c::entry(&c::snapshots, index))
}

/// Free a captured vector on the same heap that allocated it.
fn free_parts(item: Snapshot) {
    if let Some(block) = CBlock::<Part>::from_c(item.parts.as_c().cast()) {
        block.free();
    }
}

/// Shift entries back whenever the hole precedes their current position on their probe path.
fn erase(mut hole: usize) {
    free_parts(c::entry(&c::snapshots, hole).get());
    c::entry(&c::snapshots, hole).set(Snapshot::CLEAR);
    c::snapshots_used.set(c::snap_count().wrapping_sub(1));
    let mut index = hole;
    loop {
        index = (index + 1) & MASK;
        let bucket = c::entry(&c::snapshots, index);
        let item = bucket.get();
        if item.state == EMPTY {
            return;
        }
        let start = home(item.key);
        if (hole.wrapping_sub(start) & MASK) < (index.wrapping_sub(start) & MASK) {
            c::entry(&c::snapshots, hole).set(item);
            bucket.set(Snapshot::CLEAR);
            hole = index;
        }
    }
}

/// Queue only the first request for each object and flag between invalidations.
pub fn note(id: u64, flag: u32) {
    let key = id.wrapping_mul(2) | u64::from(flag & 1);
    if c::snapshot() == 0 || id == 0 || find(key).is_some() {
        return;
    }
    let count = c::snap_count();
    if count as usize >= NOCT_SNAPS * 3 / 4 || c::queued.get() as usize >= NOCT_FRESH {
        c::fail(c"snapshots_full");
        return;
    }
    let mut index = home(key);
    while c::entry(&c::snapshots, index).get().state != EMPTY {
        index = (index + 1) & MASK;
    }
    c::entry(&c::snapshots, index).set(Snapshot { key, state: PENDING, ..Snapshot::CLEAR });
    super::records_apply::bloom_mark(id);
    c::snapshots_used.set(count + 1);
    let next = c::queued.get();
    c::queued.set(next + 1);
    c::entry(&c::snapshot_keys, next as usize).set(key);
    // The last join left the event set: X4's thread, waiting for this capture, would come back at once, round after
    // round, and take the lock of the simulation's lookups each time.
    if let Some(event) = c::snapshot_event() {
        event.reset();
    }
}

/// Invalidate both forms of the object. Capture rechecks any outstanding queued keys.
pub fn invalidate(id: u64) {
    for flag in 0..2 {
        if let Some(index) = index_of(id.wrapping_mul(2) | flag) {
            erase(index);
            c::add_dropped();
        }
    }
}

/// Forget one form of an object: its next request takes the parts anew.
pub fn drop_key(key: u64) {
    if let Some(index) = index_of(key) {
        erase(index);
    }
}

/// Free every allocation before clearing the table and discarding queued keys.
pub fn clear() {
    for index in 0..NOCT_SNAPS {
        free_parts(c::entry(&c::snapshots, index).get());
    }
    for index in 0..NOCT_SNAPS {
        c::entry(&c::snapshots, index).set(Snapshot::CLEAR);
    }
    c::snapshots_used.set(0);
    c::queued.set(0);
    super::models_track::clear();
    octree_store::clear();
}
