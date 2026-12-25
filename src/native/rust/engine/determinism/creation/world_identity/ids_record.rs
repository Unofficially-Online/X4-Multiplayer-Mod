//! The saved table: record (before the seal, under the exclusive lock), lookup (before the seal under the
//! shared lock; after it without a lock, through the calling thread's cache slab) and the slab's prefetch.
use x4::{Address, Ordering};

use super::caches_read::cache_here;
use super::state::{COUNT, EPOCH, SEALED, SEALED_WRITES, STATE, TABLE};
use super::types::{CACHE_ENTRIES, CAPACITY, CacheSlab, CacheTable, Entry, PROBES, Table};

/// The table's slot where the probe for `runtime` starts (C's world_identity_bucket: murmur's finalizer
/// half).
#[inline(always)]
pub fn bucket(runtime: u64) -> usize {
    let mut x = runtime;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x as u32 as usize) & (CAPACITY - 1)
}

/// The cache slot of `runtime` in a slab.
#[inline(always)]
pub fn cache_slot(runtime: u64) -> usize {
    bucket(runtime) & (CACHE_ENTRIES - 1)
}

/// Record runtime -> saved before the seal; true when recorded now or before with the same saved ID. Refused
/// (counted) once sealed, at a different saved ID, and when the table is half full or the probe ends.
pub fn record(runtime: u64, saved: u64) -> bool {
    let Some(table) = TABLE.get() else {
        return false;
    };
    if runtime == 0 || saved == 0 {
        return false;
    }
    let bucket = bucket(runtime);
    STATE.lock.with_exclusive(|| {
        if SEALED.load(Ordering::Relaxed) != 0 {
            SEALED_WRITES.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        // The table changes: no cache until it is sealed again.
        if EPOCH.load(Ordering::Relaxed) != 0 {
            EPOCH.swap(0, Ordering::Release);
        }
        for i in 0..PROBES {
            let at = (bucket + i) & (CAPACITY - 1);
            let entry = table.at(at);
            if entry.runtime == runtime {
                return entry.saved == saved;
            }
            if entry.runtime == 0 {
                let count = COUNT.load(Ordering::Relaxed);
                if count >= (CAPACITY / 2) as i64 {
                    return false;
                }
                table.set_at(at, Entry { runtime, saved });
                COUNT.store(count + 1, Ordering::Release);
                return true;
            }
        }
        false
    })
}

/// The saved ID of `runtime` in `table` starting from precomputed `start` bucket, 0 when none.
#[inline]
pub(super) fn probe_at(table: Table, runtime: u64, start: usize) -> u64 {
    for i in 0..PROBES {
        let entry = table.at((start + i) & (CAPACITY - 1));
        if entry.runtime == runtime {
            return entry.saved;
        }
        if entry.runtime == 0 {
            break;
        }
    }
    0
}

/// The saved ID of `runtime` in `table`, 0 when none (C's world_identity_probe).
pub fn probe(table: Table, runtime: u64) -> u64 {
    probe_at(table, runtime, bucket(runtime))
}

/// The saved ID of `runtime`, 0 when none (C's world_identity_lookup; about 45 modules, any thread).
pub fn lookup(runtime: u64) -> u64 {
    let Some(table) = TABLE.get() else {
        return 0;
    };
    if runtime == 0 {
        return 0;
    }
    // The seal was published under the exclusive lock, after every writer left.
    if SEALED.load(Ordering::Acquire) != 0 {
        let Some((slab, entries)) = cache_here() else {
            return probe(table, runtime);
        };
        let mode = STATE.memo_mode.load(Ordering::Relaxed);
        if mode != 0 {
            return super::steps_find::lookup(runtime, mode, slab, || {
                cached_lookup(table, runtime, slab, entries)
            });
        }
        return cached_lookup(table, runtime, slab, entries);
    }
    STATE.lock.with_shared(|| probe(table, runtime))
}

/// The original lookup through the thread's valid slab.
#[inline]
pub(super) fn cached_lookup(table: Table, runtime: u64, slab: &CacheSlab, entries: CacheTable) -> u64 {
    let hash = bucket(runtime);
    let at = hash & (CACHE_ENTRIES - 1);
    let cached = entries.at(at);
    if cached.runtime == runtime {
        slab.hits.bump();
        return cached.saved;
    }
    let saved = probe_at(table, runtime, hash);
    entries.set_at(at, Entry { runtime, saved });
    slab.misses.bump();
    saved
}

/// Prefetch the calling thread's cache entry of `runtime` ahead of `lookup`; no state changes but the slab's
/// first use (C's world_identity_prefetch; the pathing threads).
pub fn prefetch(runtime: u64) {
    if TABLE.get().is_none() || runtime == 0 || SEALED.load(Ordering::Acquire) == 0 {
        return;
    }
    if let Some((_, entries)) = cache_here() {
        x4::mem::prefetch(Address::new(entries.as_ptr().wrapping_add(cache_slot(runtime)) as usize));
    }
}
