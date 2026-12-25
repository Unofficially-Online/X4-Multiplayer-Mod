//! What the world identities keep. Hubs (C reads and writes them by name: gate.c's stats, the neighbours'
//! checks, every test that builds its own table): the table, its counters, the seal, the patch words and
//! switches, the reverse index's counters, the cache epoch and the portable-key switch and generation that
//! world_created writes. The rest is the module's own: the table's lock (writes before the seal), the
//! per-thread cache slabs, and the reverse index under its own lock.
use x4::crt::CBlock;
use x4::sync::SrwLock;
use x4::{Address, AtomicI32, AtomicI64, Cell, Flag, ThreadLocal};

use super::types::{CACHE_SLABS, CacheSlab, RevEntry, Table};

x4::hub! {
    /// The saved table, runtime ID -> saved ID (NULL until the install; tests allocate their own).
    pub static TABLE: Cell<Option<Table>> = Cell::new(None) => "world_identities";
}
x4::hub! {
    /// X4's import calls during the load.
    pub static CALLS: AtomicI64 = AtomicI64::new(0) => "world_identity_calls";
}
x4::hub! {
    /// Entries in the table (interlocked reads; written under the table's lock).
    pub static COUNT: AtomicI64 = AtomicI64::new(0) => "world_identity_count";
}
x4::hub! {
    /// Imports whose ID could not be recorded (stop 71 at the seal when any).
    pub static FAILURES: AtomicI64 = AtomicI64::new(0) => "world_identity_failures";
}
x4::hub! {
    /// Imports outside the load (passed through, not recorded).
    pub static LATE: AtomicI64 = AtomicI64::new(0) => "world_identity_late";
}
x4::hub! {
    /// Writes refused after the seal.
    pub static SEALED_WRITES: AtomicI64 = AtomicI64::new(0) => "world_identity_sealed_writes";
}
x4::hub! {
    /// 1 from the first live frame on: the table never changes after it, a later write is refused.
    pub static SEALED: AtomicI32 = AtomicI32::new(0) => "world_identity_sealed";
}
x4::hub! {
    /// The import entry's first 8 bytes as X4 ships them.
    pub static ORIGINAL_WORD: Cell<u64> = Cell::new(0) => "world_identity_original_word";
}
x4::hub! {
    /// The same 8 bytes with our jump (gate.c checks the entry still holds them).
    pub static PATCHED_WORD: Cell<u64> = Cell::new(0) => "world_identity_patched_word";
}
x4::hub! {
    /// 1 while the import entry jumps to us.
    pub static INSTALLED: Flag = Flag::new(false) => "world_identity_installed";
}
x4::hub! {
    /// 1 once the stop put X4's entry back.
    pub static RESTORED: Flag = Flag::new(false) => "world_identity_restored";
}
x4::hub! {
    /// Reverse index builds.
    pub static REV_BUILDS: AtomicI64 = AtomicI64::new(0) => "world_identity_rev_builds";
}
x4::hub! {
    /// Saved -> runtime answers the index gave.
    pub static REV_HITS: AtomicI64 = AtomicI64::new(0) => "world_identity_rev_hits";
}
x4::hub! {
    /// Saved -> runtime answers by a walk of the table.
    pub static REV_WALKS: AtomicI64 = AtomicI64::new(0) => "world_identity_rev_walks";
}
x4::hub! {
    /// The last index build's time in microseconds.
    pub static REV_BUILD_US: AtomicI64 = AtomicI64::new(0) => "world_identity_rev_build_us";
}
x4::hub! {
    /// Entries of the reverse index.
    pub static REV_N: Cell<u32> = Cell::new(0) => "world_identity_rev_n";
}
x4::hub! {
    /// The caches' epoch: 0 off (the table may change), a new value at each seal.
    pub static EPOCH: AtomicI64 = AtomicI64::new(0) => "world_id_epoch";
}
x4::hub! {
    /// 1: world_identity_key answers created IDs too; armed once before the first gated frame by
    /// world_created.
    pub static PORTABLE_CREATED: AtomicI32 = AtomicI32::new(0) => "world_portable_created";
}
x4::hub! {
    /// Bumped by world_created at every change of its table: consumers that cache keys revalidate.
    pub static CREATED_GENERATION: AtomicI64 = AtomicI64::new(0) => "world_created_generation";
}

/// Cache-line-isolated wrapper around `CacheSlab` so adjacent worker threads never false-share `hits`/`misses`.
#[repr(align(64))]
pub struct AlignedSlab {
    /// Underlying C-layout-compatible `CacheSlab`.
    pub slab: CacheSlab,
}

impl AlignedSlab {
    /// An unallocated cache-line-isolated slab.
    pub const fn new() -> Self {
        Self { slab: CacheSlab::new() }
    }
}

/// The module's state that is no hub.
#[repr(C, align(16))]
pub struct State {
    /// Per-thread step caches, assigned in the same order as the existing slabs.
    pub memo: [super::steps_find::Memo; CACHE_SLABS],
    /// Requested step cache mode, latched at the seal.
    pub memo_mode: x4::AtomicU32,
    /// The table's lock: records exclusive, lookups before the seal shared; the seal takes it once.
    pub lock: SrwLock,
    /// The per-thread caches, one thread each, isolated on distinct 64-byte cache lines.
    pub slabs: [AlignedSlab; CACHE_SLABS],
    /// The next slab a new thread takes (interlocked).
    pub slab_next: AtomicI32,
    /// Seals so far (the epoch's source).
    pub epochs: Cell<i64>,
    /// The reverse index: the table's entries sorted by saved ID, then runtime ID (C's heap block).
    pub rev: Cell<Option<CBlock<RevEntry>>>,
    /// The table the index was built from.
    pub rev_table: Cell<Address>,
    /// The table's count when the index was built (-1: never built).
    pub rev_count: Cell<i64>,
    /// The seal epoch when the index was built (0: unsealed/unbuilt).
    pub rev_epoch: Cell<i64>,
    /// The reverse index's lock.
    pub rev_lock: SrwLock,
}

/// The one state.
pub static STATE: State = State {
    memo: [const { super::steps_find::Memo::new() }; CACHE_SLABS],
    memo_mode: x4::AtomicU32::new(0),
    lock: SrwLock::new(),
    slabs: [const { AlignedSlab::new() }; CACHE_SLABS],
    slab_next: AtomicI32::new(0),
    epochs: Cell::new(0),
    rev: Cell::new(None),
    rev_table: Cell::new(Address::new(0)),
    rev_count: Cell::new(-1),
    rev_epoch: Cell::new(0),
    rev_lock: SrwLock::new(),
};

/// This thread's slab: -1 not taken yet, -2 none left (C's `_Thread_local world_id_slab`).
pub static SLAB_HERE: ThreadLocal<i32> = ThreadLocal::new(-1);
