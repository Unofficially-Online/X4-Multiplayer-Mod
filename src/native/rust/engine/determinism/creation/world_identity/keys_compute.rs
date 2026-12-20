//! Portable keys: the saved ID, else (when world_created armed them) the created ID, each with its class.
use x4::{Address, Cell, Ordering};

use super::c_api;
use super::caches_read::table_address;
use super::ids_record::lookup;
use super::state::{COUNT, CREATED_GENERATION, EPOCH, PORTABLE_CREATED, SEALED, SLAB_HERE, STATE};
use super::types::{CACHE_SLABS, Entry, KEY_CREATED, KEY_NONE, KEY_SAVED};

/// Entries in each thread's tiny L1 saved-key front cache (power of two; indexed without hashing).
const SAVED_FRONT_SLOTS: usize = 8;

/// Per-slab tiny L1 cache of sealed saved-ID answers; only the thread owning the slab writes here.
#[repr(align(64))]
struct SavedFront {
    /// Seal epoch these entries belong to (0: empty).
    epoch: Cell<i64>,
    /// Saved-table count when validated.
    count: Cell<i64>,
    /// Saved-table pointer when validated.
    table: Cell<Address>,
    /// Direct-mapped non-zero saved entries (runtime 0: empty).
    entries: Cell<[Entry; SAVED_FRONT_SLOTS]>,
}

impl SavedFront {
    /// Empty front cache slots.
    const EMPTY: [Entry; SAVED_FRONT_SLOTS] = [Entry { runtime: 0, saved: 0 }; SAVED_FRONT_SLOTS];

    /// Initial empty front cache before any seal.
    const fn new() -> Self {
        Self {
            epoch: Cell::new(0),
            count: Cell::new(0),
            table: Cell::new(Address::new(0)),
            entries: Cell::new(Self::EMPTY),
        }
    }

    /// Clear entries and bind this front cache to the current sealed table snapshot.
    #[cold]
    #[inline(never)]
    fn reset(&self, epoch: i64, count: i64, table: Address) {
        self.entries.set(Self::EMPTY);
        self.epoch.set(epoch);
        self.count.set(count);
        self.table.set(table);
    }
}

/// Per-slab L1 saved-key caches, indexed by each thread's permanent SLAB_HERE slot.
static SAVED_FRONT: [SavedFront; CACHE_SLABS] = [const { SavedFront::new() }; CACHE_SLABS];

/// Look up `runtime` in the calling thread's tiny L1 saved-key cache when the table is sealed.
#[inline]
fn saved_front_get(runtime: u64) -> u64 {
    if SEALED.load(Ordering::Acquire) == 0 || STATE.memo_mode.load(Ordering::Relaxed) != 0 {
        return 0;
    }
    let s = SLAB_HERE.get();
    if s < 0 {
        return 0;
    }
    let epoch = EPOCH.load(Ordering::Acquire);
    if epoch == 0 {
        return 0;
    }
    let front = &SAVED_FRONT[s as usize];
    if front.epoch.get() != epoch
        || front.count.get() != COUNT.load(Ordering::Acquire)
        || front.table.get() != table_address()
    {
        return 0;
    }
    let entry = front.entries.at(runtime as usize & (SAVED_FRONT_SLOTS - 1));
    if entry.runtime == runtime {
        STATE.slabs[s as usize].hits.bump();
        return entry.saved;
    }
    0
}

/// Store a non-zero sealed saved-ID answer into the calling thread's tiny L1 saved-key cache.
#[inline]
fn saved_front_put(runtime: u64, saved: u64) {
    if SEALED.load(Ordering::Acquire) == 0 || STATE.memo_mode.load(Ordering::Relaxed) != 0 {
        return;
    }
    let s = SLAB_HERE.get();
    if s < 0 {
        return;
    }
    let epoch = EPOCH.load(Ordering::Acquire);
    if epoch == 0 {
        return;
    }
    let count = COUNT.load(Ordering::Acquire);
    let table = table_address();
    let front = &SAVED_FRONT[s as usize];
    if front.epoch.get() != epoch || front.count.get() != count || front.table.get() != table {
        front.reset(epoch, count, table);
    }
    front.entries.set_at(runtime as usize & (SAVED_FRONT_SLOTS - 1), Entry { runtime, saved });
}

/// The portable keys include created IDs (C's world_key_portable).
#[inline]
pub fn portable() -> bool {
    PORTABLE_CREATED.load(Ordering::Acquire) != 0
}

/// The portable key of `runtime` and its class: saved, else created, else (0, NONE) (C's world_identity_key).
#[inline]
pub fn key(runtime: u64) -> (u64, u32) {
    if runtime == 0 {
        return (0, KEY_NONE);
    }
    let fast = saved_front_get(runtime);
    if fast != 0 {
        return (fast, KEY_SAVED);
    }
    let saved = lookup(runtime);
    if saved != 0 {
        saved_front_put(runtime, saved);
        return (saved, KEY_SAVED);
    }
    if portable() {
        let created = c_api::created_lookup(runtime);
        if created != 0 {
            return (created, KEY_CREATED);
        }
    }
    (0, KEY_NONE)
}

/// The keys' generation for consumers' caches: the created table's, 0 while the portable keys are off (the
/// saved table never changes after the seal) (C's world_identity_generation).
#[inline]
pub fn generation() -> u64 {
    if portable() { CREATED_GENERATION.load(Ordering::Acquire) as u64 } else { 0 }
}
