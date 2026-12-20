//! Zero-freeze Copy-on-Write page arena and O(1) tick-stamped snapshot ring for autosave and join-in-progress.
//! `MoveWorker` freezes a generation in O(1) and clones a page into the shadow slab only on first write.

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

/// Default page payload size in bytes for runtime CoW snapshots.
pub const RUNTIME_PAGE_BYTES: usize = 256;
/// Default number of live pages tracked in the runtime `.bss` CoW arena.
pub const RUNTIME_PAGES: usize = 256;
/// Default shadow slab capacity (number of CoW-cloned pages per in-flight snapshot).
pub const RUNTIME_SHADOW_SLOTS: usize = 128;
/// Default maximum entities indexed in the runtime `.bss` CoW arena.
pub const RUNTIME_MAX_ENTITIES: usize = 512;
/// Fixed ring capacity storing completed snapshot receipts for join-in-progress and telemetry.
pub const SNAPSHOT_RING_CAP: usize = 8;

/// Sentinel indicating a page has no shadow clone in the active generation.
const NO_SHADOW: u32 = u32::MAX;

/// Packed atomic metadata for one page: upper 32 bits hold `cow_gen`, lower 32 bits hold `shadow_slot`.
#[inline]
const fn pack_meta(gen_id: u32, slot: u32) -> u64 {
    ((gen_id as u64) << 32) | (slot as u64)
}

/// Unpack `(cow_gen, shadow_slot)` from a page's packed atomic metadata word.
#[inline]
const fn unpack_meta(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, packed as u32)
}

/// Outcome returned by `write_intercept_page` before `MoveWorker` mutates a live page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterceptResult {
    /// No snapshot is currently active; caller mutates the live page directly.
    PassThrough,
    /// Page was already cloned into `shadow_slot` for the active snapshot generation.
    AlreadyCloned {
        /// Shadow slab slot holding the frozen original copy of this page.
        shadow_slot: u32,
    },
    /// Page was freshly copied into `shadow_slot` prior to mutation.
    Cloned {
        /// Newly allocated shadow slab slot holding the frozen original copy.
        shadow_slot: u32,
    },
    /// Shadow slab exhausted; the active snapshot is marked aborted fail-closed.
    ShadowFull,
    /// Requested `page_id` is out of bounds for this arena.
    InvalidPage,
}

/// Entity descriptor mapping a canonical runtime ID to its slice inside a CoW-tracked page.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntityRef {
    /// Canonical deterministic entity runtime ID (`RID`) used for RID-sorted streaming.
    pub rid: u64,
    /// Sector identifier for grouping and tie-breaking.
    pub sector_id: u32,
    /// Backing page index inside the `CowArena`.
    pub page_id: u32,
    /// Byte offset inside the backing page.
    pub offset: u16,
    /// Payload byte length inside the backing page.
    pub len: u16,
    /// Entity class/category tag.
    pub kind: u16,
    /// Entity flags.
    pub flags: u16,
    /// Snapshot generation at which this entity became visible (newer entities are excluded from older freezes).
    pub born_gen: u32,
}

impl EntityRef {
    /// Empty zero-initialized entity descriptor for static `.bss` tables.
    pub const EMPTY: Self =
        Self { rid: 0, sector_id: 0, page_id: 0, offset: 0, len: 0, kind: 0, flags: 0, born_gen: 0 };
}

/// Immutable receipt recorded into the snapshot ring when a CoW snapshot completes or aborts.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SnapshotReceipt {
    /// Simulation tick at which this snapshot was frozen.
    pub tick: u64,
    /// Monotonic snapshot generation identifier.
    pub gen_id: u32,
    /// Number of frozen entities included in this snapshot.
    pub entity_count: u32,
    /// Number of live pages cloned into the shadow slab during background serialization.
    pub pages_cloned: u32,
    /// Total serialized bytes emitted across all chunks.
    pub total_bytes: u64,
    /// Running 64-bit FNV-1a digest over the canonical serialized stream.
    pub digest64: u64,
    /// Running 256-bit 4-lane keyed FNV digest over the canonical serialized stream.
    pub digest256: [u8; 32],
    /// True when the snapshot completed cleanly without shadow overflow or abort.
    pub ok: bool,
}

impl SnapshotReceipt {
    /// Empty zero-initialized snapshot receipt for `.bss` ring storage.
    pub const EMPTY: Self = Self {
        tick: 0,
        gen_id: 0,
        entity_count: 0,
        pages_cloned: 0,
        total_bytes: 0,
        digest64: 0,
        digest256: [0; 32],
        ok: false,
    };
}

/// Fixed-size ring buffer storing the most recent completed `SnapshotReceipt` records.
#[repr(C)]
pub struct SnapshotRing<const CAP: usize = SNAPSHOT_RING_CAP> {
    /// Ring slots storing recent receipts.
    slots: Cell<[SnapshotReceipt; CAP]>,
    /// Next write position (monotonic counter; index is `head % CAP`).
    head: AtomicU64,
}

impl<const CAP: usize> SnapshotRing<CAP> {
    /// Const-initialize an empty snapshot receipt ring in `.bss`.
    pub const fn new() -> Self {
        Self { slots: Cell::new([SnapshotReceipt::EMPTY; CAP]), head: AtomicU64::new(0) }
    }

    /// Clear all recorded receipts and reset the ring head to zero.
    pub fn clear(&self) {
        self.slots.fill(SnapshotReceipt::EMPTY);
        self.head.store(0, Release);
    }

    /// Push one completed snapshot receipt into the fixed ring without heap allocation.
    pub fn push(&self, receipt: SnapshotReceipt) {
        if CAP == 0 {
            return;
        }
        let seq = self.head.load(Relaxed);
        self.slots.set_at((seq as usize) % CAP, receipt);
        self.head.store(seq.wrapping_add(1), Release);
    }

    /// Return the total number of receipts ever recorded.
    pub fn total_recorded(&self) -> u64 {
        self.head.load(Acquire)
    }

    /// Return the most recent receipt if any has been recorded.
    pub fn latest(&self) -> Option<SnapshotReceipt> {
        if CAP == 0 {
            return None;
        }
        let total = self.head.load(Acquire);
        if total == 0 {
            return None;
        }
        Some(self.slots.at(((total - 1) as usize) % CAP))
    }

    /// Look up a recorded receipt matching `tick`, scanning newest to oldest.
    pub fn find_by_tick(&self, tick: u64) -> Option<SnapshotReceipt> {
        if CAP == 0 {
            return None;
        }
        let total = self.head.load(Acquire);
        let count = (total as usize).min(CAP);
        for back in 0..count {
            let idx = ((total - 1 - back as u64) as usize) % CAP;
            let rec = self.slots.at(idx);
            if rec.tick == tick {
                return Some(rec);
            }
        }
        None
    }
}

impl<const CAP: usize> Default for SnapshotRing<CAP> {
    /// Default empty snapshot receipt ring.
    fn default() -> Self {
        Self::new()
    }
}

/// Zero-alloc Copy-on-Write page & entity arena supporting O(1) freeze and wait-free `MoveWorker` writes.
#[repr(C)]
pub struct CowArena<
    const PAGES: usize = RUNTIME_PAGES,
    const SHADOW_SLOTS: usize = RUNTIME_SHADOW_SLOTS,
    const MAX_ENTITIES: usize = RUNTIME_MAX_ENTITIES,
    const PAGE_BYTES: usize = RUNTIME_PAGE_BYTES,
> {
    /// Live mutable pages updated by `MoveWorker`.
    live_pages: Cell<[[u8; PAGE_BYTES]; PAGES]>,
    /// Shadow slab storing pre-mutation copies of pages modified during an active snapshot.
    shadow_pages: Cell<[[u8; PAGE_BYTES]; SHADOW_SLOTS]>,
    /// Per-page atomic `(cow_gen << 32) | shadow_slot` metadata for seqlock-style background reads.
    page_meta: [AtomicU64; PAGES],
    /// Registered entity descriptors indexing into `live_pages`.
    entities: Cell<[EntityRef; MAX_ENTITIES]>,
    /// Current live entity count.
    entity_count: AtomicU32,
    /// Monotonic generation counter (incremented in O(1) by `begin_cow_snapshot`).
    active_gen: AtomicU32,
    /// True while a background CoW snapshot is actively streaming.
    snapshot_active: AtomicBool,
    /// True when the active snapshot encountered a shadow slab overflow and must abort fail-closed.
    snapshot_aborted: AtomicBool,
    /// Simulation tick frozen for the active snapshot.
    snapshot_tick: AtomicU64,
    /// Entity count frozen at the moment `begin_cow_snapshot` executed.
    frozen_entity_count: AtomicU32,
    /// Number of shadow slots consumed in the active snapshot.
    shadow_used: AtomicU32,
    /// Cumulative shadow slab overflow count.
    shadow_overflows: AtomicU64,
    /// Ring history of recent completed snapshots.
    ring: SnapshotRing<SNAPSHOT_RING_CAP>,
}

impl<const PAGES: usize, const SHADOW_SLOTS: usize, const MAX_ENTITIES: usize, const PAGE_BYTES: usize>
    CowArena<PAGES, SHADOW_SLOTS, MAX_ENTITIES, PAGE_BYTES>
{
    /// Const-initialize a zeroed CoW page and entity arena in `.bss`.
    pub const fn new() -> Self {
        Self {
            live_pages: Cell::new([[0u8; PAGE_BYTES]; PAGES]),
            shadow_pages: Cell::new([[0u8; PAGE_BYTES]; SHADOW_SLOTS]),
            page_meta: [const { AtomicU64::new(pack_meta(0, NO_SHADOW)) }; PAGES],
            entities: Cell::new([EntityRef::EMPTY; MAX_ENTITIES]),
            entity_count: AtomicU32::new(0),
            active_gen: AtomicU32::new(0),
            snapshot_active: AtomicBool::new(false),
            snapshot_aborted: AtomicBool::new(false),
            snapshot_tick: AtomicU64::new(0),
            frozen_entity_count: AtomicU32::new(0),
            shadow_used: AtomicU32::new(0),
            shadow_overflows: AtomicU64::new(0),
            ring: SnapshotRing::new(),
        }
    }

    /// Reset all pages, entities, snapshot state, and ring history to empty.
    pub fn clear(&self) {
        self.snapshot_active.store(false, Release);
        self.snapshot_aborted.store(false, Release);
        self.entity_count.store(0, Release);
        self.frozen_entity_count.store(0, Release);
        self.shadow_used.store(0, Release);
        self.snapshot_tick.store(0, Release);
        self.active_gen.store(0, Release);
        for meta in &self.page_meta {
            meta.store(pack_meta(0, NO_SHADOW), Relaxed);
        }
        self.live_pages.fill([0u8; PAGE_BYTES]);
        self.shadow_pages.fill([0u8; PAGE_BYTES]);
        self.entities.fill(EntityRef::EMPTY);
        self.ring.clear();
    }

    /// Return true when a CoW snapshot is currently active.
    pub fn is_snapshot_active(&self) -> bool {
        self.snapshot_active.load(Acquire)
    }

    /// Return true when the active snapshot was aborted (e.g. shadow slab overflow).
    pub fn is_snapshot_aborted(&self) -> bool {
        self.snapshot_aborted.load(Acquire)
    }

    /// Return the frozen simulation tick of the active snapshot.
    pub fn snapshot_tick(&self) -> u64 {
        self.snapshot_tick.load(Acquire)
    }

    /// Return the active snapshot generation identifier.
    pub fn active_gen(&self) -> u32 {
        self.active_gen.load(Acquire)
    }

    /// Return the number of entities frozen at snapshot begin.
    pub fn frozen_entity_count(&self) -> usize {
        (self.frozen_entity_count.load(Acquire) as usize).min(MAX_ENTITIES)
    }

    /// Return the number of live entities currently registered.
    pub fn live_entity_count(&self) -> usize {
        (self.entity_count.load(Acquire) as usize).min(MAX_ENTITIES)
    }

    /// Return the number of pages CoW-cloned into the shadow slab during the active snapshot.
    pub fn shadow_used(&self) -> u32 {
        self.shadow_used.load(Acquire)
    }

    /// Return the cumulative shadow overflow count.
    pub fn shadow_overflows(&self) -> u64 {
        self.shadow_overflows.load(Relaxed)
    }

    /// Access the completed snapshot receipt ring.
    pub fn ring(&self) -> &SnapshotRing<SNAPSHOT_RING_CAP> {
        &self.ring
    }

    /// Read entity descriptor at slot `idx` if within bounds.
    pub fn entity_at(&self, idx: usize) -> Option<EntityRef> {
        if idx < self.live_entity_count() { Some(self.entities.at(idx)) } else { None }
    }

    /// Register one entity descriptor pointing to `[offset..offset+len]` inside `page_id`.
    pub fn register_entity(&self, mut entry: EntityRef) -> Option<usize> {
        let idx = self.entity_count.load(Relaxed) as usize;
        if idx >= MAX_ENTITIES || (entry.page_id as usize) >= PAGES {
            return None;
        }
        let end = (entry.offset as usize).saturating_add(entry.len as usize);
        if end > PAGE_BYTES {
            return None;
        }
        entry.born_gen = self.active_gen.load(Acquire);
        self.entities.set_at(idx, entry);
        self.entity_count.store((idx + 1) as u32, Release);
        Some(idx)
    }

    /// Freeze an immutable tick-stamped page & entity generation in O(1) without copying any pages.
    pub fn begin_cow_snapshot(&self, tick: u64) -> Option<u32> {
        if self.snapshot_active.load(Acquire) {
            return None;
        }
        let mut next_gen = self.active_gen.load(Relaxed).wrapping_add(1);
        if next_gen == 0 {
            for meta in &self.page_meta {
                meta.store(pack_meta(0, NO_SHADOW), Relaxed);
            }
            next_gen = 1;
        }
        let live_entities = self.entity_count.load(Relaxed);
        self.shadow_used.store(0, Relaxed);
        self.snapshot_aborted.store(false, Relaxed);
        self.snapshot_tick.store(tick, Relaxed);
        self.frozen_entity_count.store(live_entities, Relaxed);
        self.active_gen.store(next_gen, Release);
        self.snapshot_active.store(true, Release);
        Some(next_gen)
    }

    /// Copy-on-Write write barrier invoked by `MoveWorker` before mutating `page_id`.
    /// Clones the original page into the shadow slab at most once per active snapshot generation.
    pub fn write_intercept_page(&self, page_id: usize) -> InterceptResult {
        if page_id >= PAGES {
            return InterceptResult::InvalidPage;
        }
        if !self.snapshot_active.load(Acquire) {
            return InterceptResult::PassThrough;
        }
        let cur_gen = self.active_gen.load(Relaxed);
        let (meta_gen, meta_slot) = unpack_meta(self.page_meta[page_id].load(Relaxed));
        if meta_gen == cur_gen && meta_slot != NO_SHADOW {
            return InterceptResult::AlreadyCloned { shadow_slot: meta_slot };
        }
        let slot = self.shadow_used.load(Relaxed) as usize;
        if slot >= SHADOW_SLOTS {
            self.shadow_overflows.fetch_add(1, Relaxed);
            self.snapshot_aborted.store(true, Release);
            return InterceptResult::ShadowFull;
        }
        // Copy intact original page into the private shadow slot before publishing the redirect.
        let original = self.live_pages.at(page_id);
        self.shadow_pages.set_at(slot, original);
        self.shadow_used.store((slot + 1) as u32, Release);
        self.page_meta[page_id].store(pack_meta(cur_gen, slot as u32), Release);
        InterceptResult::Cloned { shadow_slot: slot as u32 }
    }

    /// Write `data` into live `page_id` at `offset`, automatically running `write_intercept_page` first.
    pub fn write_page_bytes(&self, page_id: usize, offset: usize, data: &[u8]) -> InterceptResult {
        let res = self.write_intercept_page(page_id);
        if matches!(res, InterceptResult::InvalidPage) {
            return res;
        }
        let end = offset.saturating_add(data.len());
        if end > PAGE_BYTES {
            return InterceptResult::InvalidPage;
        }
        let mut page = self.live_pages.at(page_id);
        page[offset..end].copy_from_slice(data);
        self.live_pages.set_at(page_id, page);
        res
    }

    /// Read the frozen snapshot view of `page_id` into `dst` (seqlock-safe against concurrent `MoveWorker` writes).
    pub fn read_frozen_page(&self, page_id: usize, dst: &mut [u8; PAGE_BYTES]) -> bool {
        if page_id >= PAGES {
            return false;
        }
        let cur_gen = self.active_gen.load(Acquire);
        let (meta_gen1, slot1) = unpack_meta(self.page_meta[page_id].load(Acquire));
        if meta_gen1 == cur_gen && (slot1 as usize) < SHADOW_SLOTS {
            *dst = self.shadow_pages.at(slot1 as usize);
            return true;
        }
        *dst = self.live_pages.at(page_id);
        // Re-check page metadata: if MoveWorker intercepted mid-copy, re-read the immutable shadow slot.
        let (meta_gen2, slot2) = unpack_meta(self.page_meta[page_id].load(Acquire));
        if meta_gen2 == cur_gen && (slot2 as usize) < SHADOW_SLOTS {
            *dst = self.shadow_pages.at(slot2 as usize);
        }
        true
    }

    /// Read the live (latest mutated) view of `page_id` into `dst`.
    pub fn read_live_page(&self, page_id: usize, dst: &mut [u8; PAGE_BYTES]) -> bool {
        if page_id >= PAGES {
            return false;
        }
        *dst = self.live_pages.at(page_id);
        true
    }

    /// Complete the active snapshot, record its receipt in the ring, and release the shadow slab.
    pub fn finish_cow_snapshot(
        &self,
        total_bytes: u64,
        digest64: u64,
        digest256: [u8; 32],
    ) -> Option<SnapshotReceipt> {
        if !self.snapshot_active.load(Acquire) {
            return None;
        }
        let receipt = SnapshotReceipt {
            tick: self.snapshot_tick.load(Relaxed),
            gen_id: self.active_gen.load(Relaxed),
            entity_count: self.frozen_entity_count.load(Relaxed),
            pages_cloned: self.shadow_used.load(Relaxed),
            total_bytes,
            digest64,
            digest256,
            ok: !self.snapshot_aborted.load(Acquire),
        };
        self.ring.push(receipt);
        self.snapshot_active.store(false, Release);
        Some(receipt)
    }
}

impl<const PAGES: usize, const SHADOW_SLOTS: usize, const MAX_ENTITIES: usize, const PAGE_BYTES: usize>
    Default for CowArena<PAGES, SHADOW_SLOTS, MAX_ENTITIES, PAGE_BYTES>
{
    /// Default zero-initialized CoW arena.
    fn default() -> Self {
        Self::new()
    }
}
