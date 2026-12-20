//! The world identities' sizes and records (C's world_identity/types.h).
use x4::c::Opaque;
use x4::{Address, Cell, OwnTable};

/// Slots of the saved table; at most half full: 2.1 million saved objects, where a large save imports about
/// half a million (C's WORLD_IDENTITY_CAPACITY).
pub const CAPACITY: usize = 4_194_304;
/// Slots one record or lookup probes from the bucket on (C's WORLD_IDENTITY_PROBES).
pub const PROBES: usize = 256;
/// Per-thread cache slabs; threads after the last ask the table (C's WORLD_ID_CACHE_SLABS).
pub const CACHE_SLABS: usize = 32;
/// Entries of one slab, a power of two: 1 MB a slab (C's WORLD_ID_CACHE_ENTRIES).
pub const CACHE_ENTRIES: usize = 65_536;
/// The thunk page offset of X4's import through its copied prologue (C's `thunk + 944`).
pub const ORIGINAL_SLOT_OFFSET: u32 = 944;
/// The pair's dispatch jump after the slot's start, where X4's entry jumps (C's `thunk + 976`).
pub const DISPATCH_OFFSET: usize = 32;
/// The jump opcode the patched entry word starts with (`e9 rel32`).
pub const JUMP_OPCODE: u8 = 0xe9;
/// The length of the jump the displacement counts from.
pub const JUMP_LENGTH: usize = 5;
/// The object's runtime ID field (X4's component ID at +8).
pub const RUNTIME_ID_OFFSET: usize = 8;

/// The key's class: by saved ID (C's WORLD_KEY_SAVED). Every ordering consumer orders SAVED, then CREATED,
/// then NONE.
pub const KEY_SAVED: u32 = 0;
/// The key's class: by created ID, determinism/creation/world_created (C's WORLD_KEY_CREATED).
pub const KEY_CREATED: u32 = 1;
/// The key's class: none; the consumer's own local fallback (C's WORLD_KEY_NONE). An object is NONE during
/// its creation frame on every client and CREATED from the next gate boundary on.
pub const KEY_NONE: u32 = 2;

/// X4's import function: (object, the save's ID text) -> success (C's world_identity_fn).
pub type ImportFn = extern "C" fn(Opaque, Opaque) -> u8;

/// One slot of the saved table (C's world_identity_entry); runtime 0: empty.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Entry {
    /// The object's runtime ID on this client.
    pub runtime: u64,
    /// Its saved UniverseID, the same on every client.
    pub saved: u64,
}
x4::plain_struct!(Entry { runtime, saved });

/// The saved table: CAPACITY slots, open addressing (C's `world_identities`).
pub type Table = OwnTable<Entry, CAPACITY>;
/// One slab's entries, direct-mapped by the table's bucket (C's `world_id_cache_entry *`).
pub type CacheTable = OwnTable<Entry, CACHE_ENTRIES>;

/// One thread's cache of the sealed table (C's world_id_cache_slab): valid while its epoch, table and count
/// are the table's; its counters are read without a lock for the status rows.
#[repr(C)]
pub struct CacheSlab {
    /// The entries, allocated at the slab's first use and zeroed whenever the table changed.
    pub entries: Cell<Option<CacheTable>>,
    /// The seal the entries belong to.
    pub epoch: Cell<i64>,
    /// The table's count when the entries were zeroed.
    pub count: Cell<i64>,
    /// The table the entries belong to.
    pub table: Cell<Address>,
    /// Lookups the slab answered.
    pub hits: Cell<u64>,
    /// Lookups that asked the table.
    pub misses: Cell<u64>,
}
x4::cell_struct!(CacheSlab { entries, epoch, count, table, hits, misses });

impl CacheSlab {
    /// A slab no thread took yet.
    pub const fn new() -> Self {
        Self {
            entries: Cell::new(None),
            epoch: Cell::new(0),
            count: Cell::new(0),
            table: Cell::new(Address::new(0)),
            hits: Cell::new(0),
            misses: Cell::new(0),
        }
    }
}

/// One entry of the reverse index (C's world_identity_rev_entry), ordered by saved ID, then runtime ID.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RevEntry {
    /// The saved UniverseID.
    pub saved: u64,
    /// The runtime ID it was recorded for.
    pub runtime: u64,
}
x4::plain_struct!(RevEntry { saved, runtime });
