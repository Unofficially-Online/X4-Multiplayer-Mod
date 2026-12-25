//! The per-thread caches of the sealed table: the busiest askers read a few hundred KB of their own instead
//! of the 64 MB table. A slab belongs to one thread; threads after the last slab ask the table. A write
//! (tests) turns the caches off until the next seal.
use x4::{Address, Ordering};

use super::state::{COUNT, EPOCH, SLAB_HERE, STATE, TABLE};
use super::types::{CACHE_SLABS, CacheSlab, CacheTable, Entry};

/// SLAB_HERE: this thread has not taken a slab yet.
const SLAB_UNTAKEN: i32 = -1;
/// SLAB_HERE: every slab was taken by another thread.
const SLAB_NONE: i32 = -2;

/// The table's address as the slabs and the reverse index remember it (0: none).
#[inline]
pub fn table_address() -> Address {
    TABLE.get().map_or(Address::new(0), |table| Address::new(table.as_ptr() as usize))
}

/// Claim the calling thread's permanent slab index once.
#[cold]
#[inline(never)]
fn claim_slab() -> i32 {
    let next = STATE.slab_next.fetch_add(1, Ordering::SeqCst);
    let slab = if next < CACHE_SLABS as i32 { next } else { SLAB_NONE };
    SLAB_HERE.set(slab);
    slab
}

/// Allocate or clear a slab whose cached epoch, table or count no longer matches the live table.
#[cold]
#[inline(never)]
fn refresh_slab(
    slot: usize,
    slab: &'static CacheSlab,
    epoch: i64,
    table: Address,
    count: i64,
) -> Option<(&'static CacheSlab, CacheTable)> {
    if slab.entries.get().is_none() {
        slab.entries.set(CacheTable::allocate());
        crate::diagnostics::mem_count::buffer(&slab.entries);
    }
    let entries = slab.entries.get()?;
    entries.with_mut(|all| all.fill(Entry::default()));
    STATE.memo[slot].invalidate();
    slab.epoch.set(epoch);
    slab.table.set(table);
    slab.count.set(count);
    Some((slab, entries))
}

/// The calling thread's slab and its entries, valid for the table as it is now; None while the caches are
/// off, for a thread without a slab, and when its entries cannot be allocated (C's world_id_cache_here).
#[inline]
pub fn cache_here() -> Option<(&'static CacheSlab, CacheTable)> {
    let mut s = SLAB_HERE.get();
    if s < 0 {
        if s != SLAB_UNTAKEN {
            return None;
        }
        s = claim_slab();
        if s < 0 {
            return None;
        }
    }
    let epoch = EPOCH.load(Ordering::Acquire);
    if epoch == 0 {
        return None;
    }
    let slab = &STATE.slabs[s as usize].slab;
    let count = COUNT.load(Ordering::Acquire);
    let table = table_address();
    if slab.epoch.get() == epoch && slab.table.get() == table && slab.count.get() == count {
        return slab.entries.get().map(|entries| (slab, entries));
    }
    refresh_slab(s as usize, slab, epoch, table, count)
}

/// Return `(slot, slab, entries)` for the calling thread when the saved table is sealed, validating once.
#[inline]
pub(super) fn sealed_slab_here() -> Option<(usize, &'static CacheSlab, CacheTable)> {
    let mut s = SLAB_HERE.get();
    if s < 0 {
        if s != SLAB_UNTAKEN {
            return None;
        }
        s = claim_slab();
        if s < 0 {
            return None;
        }
    }
    let epoch = EPOCH.load(Ordering::Acquire);
    if epoch == 0 {
        return None;
    }
    let slot = s as usize;
    let slab = &STATE.slabs[slot].slab;
    let count = COUNT.load(Ordering::Acquire);
    let table = table_address();
    if slab.epoch.get() == epoch && slab.table.get() == table && slab.count.get() == count {
        return slab.entries.get().map(|entries| (slot, slab, entries));
    }
    refresh_slab(slot, slab, epoch, table, count).map(|(slab, entries)| (slot, slab, entries))
}

/// Cache hits, misses and slabs in use over every slab, for status rows; each slab's counters are read
/// without a lock (C's world_id_cache_counts).
pub fn cache_counts() -> (u64, u64, u32) {
    let mut hits = 0u64;
    let mut misses = 0u64;
    let mut slabs = 0u32;
    for aligned in &STATE.slabs {
        let slab = &aligned.slab;
        if slab.entries.get().is_some() {
            hits = hits.wrapping_add(slab.hits.get());
            misses = misses.wrapping_add(slab.misses.get());
            slabs += 1;
        }
    }
    (hits, misses, slabs)
}
