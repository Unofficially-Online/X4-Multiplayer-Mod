//! Thread-safe per-parent list cache, boolean flag cache, and first-8-diff ring for `perf::cam_cull`.
//!
//! Concurrency contract:
//! - Invalidation (`CHANGE_PARENT` / `Component::Cleanup`) is wait-free (`fetch_or(DIRTY, Release)`).
//! - Readers (`pipe_walk` / `MoveWorker` / `picture_window`) acquire a reader count via CAS only when
//!   `WRITING == 0 && DIRTY == 0`, verify `slot.rid == *(parent + 0x08)` against pointer reuse (ABA), read
//!   the slice, and release the reader count.
//! - Builders try-CAS `0|DIRTY -> WRITING` (zero spinning on contention: if another thread holds the slot,
//!   we simply run X4's live walk). `WRITING` clears `DIRTY` with `SeqCst` BEFORE scanning buckets; a
//!   concurrent `CHANGE_PARENT` re-sets `DIRTY`, which is preserved when `WRITING` clears via `fetch_and`.
//! - `forget()` runs ONLY on the frame thread between steps (Resync / save load / gate stop), freeing every
//!   allocated buffer and zeroing all slots.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
    fence,
};

use x4::{Address, Row, os};

use super::{scan, stats};

/// Outcome of a non-blocking safe table sweep (`try_sweep_crowded` / `try_forget`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sweep {
    /// Table was below the half-full threshold and not draining.
    NotNeeded,
    /// Table is draining, but at least one helper still holds a `TableGuard`; retry on next step.
    Deferred,
    /// Zero active readers confirmed; every buffer was freed, every slot cleared, and draining ended.
    Swept,
}

/// Slot state bit: a builder currently owns `data`/`len`/`cap`/`rid`.
const WRITING: u32 = 1 << 31;
/// Slot state bit: a parent mutation occurred; readers must miss and rebuild.
const DIRTY: u32 = 1 << 30;
/// Flag-slot state bit: slot holds a published boolean value in bit 0.
const VALID: u32 = 1 << 29;
/// Mask of active concurrent reader count in bits `0..30`.
const READERS_MASK: u32 = !(WRITING | DIRTY);
/// Open-addressing probe bound.
const TRIES: usize = 16;
/// Maximum cached child pointers per parent list (larger parents fall back to X4).
pub(super) const MAX_ENTRIES: usize = 1024;
/// Number of first compare-mode differences recorded for telemetry.
const DIFF_SLOTS: usize = 8;

/// Mix a pointer key into a table slot index (`SLOTS` must be a power of two).
#[inline(always)]
const fn bucket_of(key: usize, slots: usize) -> usize {
    let h = (key >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15usize);
    (h ^ (h >> 21)) & (slots - 1)
}

/// One open-addressed slot holding a cached slice of packed `u64` entries for a single parent.
struct ListSlot {
    /// `WRITING | DIRTY | readers`.
    state: AtomicU32,
    /// Parent pointer (`0` = unoccupied).
    key: AtomicUsize,
    /// Parent `RUNTIME_ID` (`*(parent + 0x08)`) guarding against heap-address reuse (ABA).
    rid: AtomicU64,
    /// Heap buffer of `u64` entries (`0` when `len == 0`).
    data: AtomicUsize,
    /// Number of valid `u64` entries in `data`.
    len: AtomicU32,
    /// Allocated capacity of `data` in `u64` entries.
    cap: AtomicU32,
}

impl ListSlot {
    /// Empty slot for static table initialization.
    const fn new() -> Self {
        Self {
            state: AtomicU32::new(0),
            key: AtomicUsize::new(0),
            rid: AtomicU64::new(0),
            data: AtomicUsize::new(0),
            len: AtomicU32::new(0),
            cap: AtomicU32::new(0),
        }
    }
}

/// Direct writer into a `ListSlot`'s heap buffer while `WRITING` is held (zero 8 KB stack buffer).
pub(super) struct SlotWriter<'a> {
    /// Target slot currently owned under `WRITING`.
    slot: &'a ListSlot,
    /// Current heap buffer address (`Address::NULL` until first push if previously empty).
    data: Address,
    /// Current allocated capacity in `u64` entries.
    cap: usize,
    /// Entries written so far in this build.
    len: usize,
}

impl<'a> SlotWriter<'a> {
    /// Begin writing into `slot`, reusing its existing heap allocation when present.
    fn new(slot: &'a ListSlot) -> Self {
        Self {
            slot,
            data: Address::new(slot.data.load(Relaxed)),
            cap: slot.cap.load(Relaxed) as usize,
            len: 0,
        }
    }

    /// Append one packed `u64` entry, growing `slot.data` lazily; returns `false` on overflow or OOM.
    #[inline]
    pub(super) fn push(&mut self, value: u64) -> bool {
        if self.len >= MAX_ENTRIES {
            return false;
        }
        if self.len >= self.cap || self.data.is_null() {
            let new_cap = (self.cap * 2).max(8).min(MAX_ENTRIES);
            let bytes = new_cap * size_of::<u64>();
            let grown =
                if self.data.is_null() { os::heap_alloc(bytes) } else { os::heap_realloc(self.data, bytes) };
            let Some(ptr) = grown else { return false };
            self.data = ptr;
            self.cap = new_cap;
            self.slot.data.store(ptr.value(), Relaxed);
            self.slot.cap.store(new_cap as u32, Relaxed);
        }
        self.data.offset(self.len * size_of::<u64>()).store_plain(value);
        self.len += 1;
        true
    }

    /// Commit written entry count into `slot.len` and return `(data, len)`.
    fn finish(self) -> (Address, usize) {
        self.slot.len.store(self.len as u32, Relaxed);
        (self.data, self.len)
    }
}

/// A reader leaves `slot`. A change of the parent's children while the list was walked is counted (`cc_late`): X4's own
/// walk reads the container anew at every child, ours holds what it began with.
fn leave(slot: &ListSlot) {
    if slot.state.fetch_sub(1, Release) & DIRTY != 0 {
        let _ = stats::inc(stats::Metric::Late);
        let step = super::current_step();
        let _ = LATE_FIRST.compare_exchange(0, step, Relaxed, Relaxed);
        LATE_LAST.store(step, Relaxed);
    }
}

/// A list held for one walk: its buffer stays as it is, whatever happens to the parent meanwhile.
pub(super) struct Pinned<'a> {
    /// Whose list it is.
    slot: &'a ListSlot,
    /// The parent.
    parent: Address,
    /// The packed children.
    data: Address,
    /// How many.
    len: usize,
}

impl Pinned<'_> {
    /// The children the walk began with.
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// The parent gained or lost a child since the list was made. Told before X4 changes anything: what was read
    /// of the parent before this answers false is what the list was made from.
    pub(super) fn changed(&self) -> bool {
        fence(Acquire);
        self.slot.state.load(Acquire) & DIRTY != 0
    }

    /// The tag and the child at place `i`. None: the parent's children changed since the walk began and this one is
    /// no longer among them; nothing of it is read, X4 may have freed it.
    pub(super) fn child(&self, i: usize) -> Option<(u8, Address)> {
        let (tag, child) = scan::unpack_tagged(self.data.offset(i * size_of::<u64>()).load_plain::<u64>());
        if self.changed() && !scan::holds(self.parent, child) {
            let _ = stats::inc(stats::Metric::Gone);
            return None;
        }
        Some((tag, Address::new(child)))
    }
}

/// Thread-safe open-addressed cache of per-parent `u64` pointer lists (`SLOTS` power of two).
pub(super) struct ParentCache<const SLOTS: usize> {
    /// Fixed slot array in `.bss`.
    slots: [ListSlot; SLOTS],
    /// Occupied slot count (used to trigger a safe sweep when half full).
    used: AtomicU32,
    /// True while draining active helpers before freeing buffers and clearing slots.
    draining: AtomicBool,
}

impl<const SLOTS: usize> ParentCache<SLOTS> {
    /// Empty cache table.
    pub(super) const fn new() -> Self {
        Self {
            slots: [const { ListSlot::new() }; SLOTS],
            used: AtomicU32::new(0),
            draining: AtomicBool::new(false),
        }
    }

    /// Wait-free invalidation of `key` (called from `CHANGE_PARENT` / `Cleanup`).
    #[inline]
    pub(super) fn invalidate(&self, key: usize) {
        if key == 0 {
            return;
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return;
        }
        let start = bucket_of(key, SLOTS);
        for probe in 0..TRIES {
            let slot = &self.slots[(start + probe) & (SLOTS - 1)];
            let k = slot.key.load(Acquire);
            if k == 0 {
                return;
            }
            if k == key {
                slot.state.fetch_or(DIRTY, Release);
                return;
            }
        }
    }

    /// Attempt a zero-copy, zero-clear read of a clean ABA-verified slot for `(key, rid)`, running `visit`
    /// while `READERS` pins the buffer. Returns `Some(res)` on hit, `None` on miss/dirty/draining/ABA.
    pub(super) fn with_read<R>(
        &self,
        key: usize,
        rid: u64,
        visit: impl FnOnce(&Pinned<'_>) -> R,
    ) -> Option<R> {
        if key == 0 {
            return None;
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return None;
        }
        let start = bucket_of(key, SLOTS);
        for probe in 0..TRIES {
            let slot = &self.slots[(start + probe) & (SLOTS - 1)];
            let k = slot.key.load(Acquire);
            if k == 0 {
                return None;
            }
            if k != key {
                continue;
            }
            let mut st = slot.state.load(Acquire);
            loop {
                if (st & (WRITING | DIRTY)) != 0 || (st & READERS_MASK) == READERS_MASK {
                    return None;
                }
                match slot.state.compare_exchange_weak(st, st + 1, Acquire, Relaxed) {
                    Ok(_) => break,
                    Err(next) => st = next,
                }
            }
            let result = if slot.key.load(Acquire) == key && slot.rid.load(Acquire) == rid {
                let len = slot.len.load(Relaxed) as usize;
                let data = Address::new(slot.data.load(Relaxed));
                if len == 0 || (len <= MAX_ENTRIES && !data.is_null()) {
                    Some(visit(&Pinned { slot, parent: Address::new(key), data, len }))
                } else {
                    None
                }
            } else {
                None
            };
            leave(slot);
            return result;
        }
        None
    }

    /// Build or refresh the slot for `(key, rid)` directly into `slot.data` inside `WRITING` (zero 8 KB stack
    /// buffer), then atomically transition `WRITING -> READERS = 1` (preserving any concurrent `DIRTY`) and
    /// invoke `visit` on the pinned list. Returns `None` on contention, full probe, or overflow.
    pub(super) fn build_and_visit<R>(
        &self,
        key: usize,
        rid: u64,
        fill: impl FnOnce(&mut SlotWriter<'_>) -> bool,
        visit: impl FnOnce(&Pinned<'_>) -> R,
    ) -> Option<R> {
        if key == 0 {
            return None;
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return None;
        }
        let start = bucket_of(key, SLOTS);
        let mut target: Option<(usize, bool)> = None;
        for probe in 0..TRIES {
            let idx = (start + probe) & (SLOTS - 1);
            let k = self.slots[idx].key.load(Acquire);
            if k == key {
                target = Some((idx, false));
                break;
            }
            if k == 0 {
                target = Some((idx, true));
                break;
            }
        }
        let (idx, is_new) = target?;
        let slot = &self.slots[idx];
        let acquired = if is_new {
            slot.state.compare_exchange(0, WRITING, SeqCst, Relaxed).is_ok()
        } else {
            slot.state.compare_exchange(DIRTY, WRITING, SeqCst, Relaxed).is_ok()
                || slot.state.compare_exchange(0, WRITING, SeqCst, Relaxed).is_ok()
        };
        if !acquired {
            return None;
        }

        // Publish key before scanning buckets so concurrent `invalidate(key)` sets DIRTY on this slot (`SeqCst`: the
        // scan's reads must not run ahead of it).
        if is_new {
            if slot.key.load(Acquire) != 0 {
                slot.state.fetch_and(!WRITING, Release);
                return None;
            }
            slot.key.store(key, SeqCst);
            self.used.fetch_add(1, Relaxed);
        }

        let mut writer = SlotWriter::new(slot);
        if !fill(&mut writer) {
            let _ = slot.state.fetch_update(Release, Relaxed, |_| Some(DIRTY));
            return None;
        }
        let (data, len) = writer.finish();
        slot.rid.store(rid, Release);
        // Transition `WRITING` -> `READERS = 1`, preserving any `DIRTY` set during `fill`.
        let _ = slot.state.fetch_update(Release, Relaxed, |s| Some((s & DIRTY) | 1));
        let answer = visit(&Pinned { slot, parent: Address::new(key), data, len });
        leave(slot);
        Some(answer)
    }

    /// True when the open-addressed table is more than half full.
    fn crowded(&self) -> bool {
        (self.used.load(Relaxed) as usize) >= SLOTS / 2
    }

    /// Frame thread between steps: drain and clear this table only once zero helpers hold a `TableGuard`.
    pub(super) fn try_sweep_crowded(&self) -> Sweep {
        if !self.draining.load(Relaxed) && !self.crowded() {
            return Sweep::NotNeeded;
        }
        self.try_forget()
    }

    /// Frame thread between steps (Resync / save load / gate stop): set `draining` and wipe only when zero
    /// helpers hold a `TableGuard` (otherwise defer safely to the next step while `draining` stays true).
    pub(super) fn try_forget(&self) -> Sweep {
        self.draining.store(true, SeqCst);
        if stats::any_active() {
            return Sweep::Deferred;
        }
        for slot in &self.slots {
            let ptr = Address::new(slot.data.swap(0, Relaxed));
            slot.key.store(0, Relaxed);
            slot.rid.store(0, Relaxed);
            slot.len.store(0, Relaxed);
            slot.cap.store(0, Relaxed);
            slot.state.store(0, Relaxed);
            if !ptr.is_null() {
                let _ = os::heap_free(ptr);
            }
        }
        self.used.store(0, Relaxed);
        self.draining.store(false, Release);
        Sweep::Swept
    }
}

/// One open-addressed slot holding a single boolean presence flag (zero heap allocation).
struct FlagSlot {
    /// `WRITING | DIRTY | VALID | value_bit(0)`.
    state: AtomicU32,
    /// Parent or container pointer (`0` = unoccupied).
    key: AtomicUsize,
    /// `RUNTIME_ID` ABA guard (`0` when ABA is prevented by `Component::Cleanup`).
    rid: AtomicU64,
}

impl FlagSlot {
    /// Empty flag slot for static table initialization.
    const fn new() -> Self {
        Self { state: AtomicU32::new(0), key: AtomicUsize::new(0), rid: AtomicU64::new(0) }
    }
}

/// Wait-free open-addressed boolean presence cache (`SLOTS` power of two, zero heap allocation).
pub(super) struct FlagCache<const SLOTS: usize> {
    /// Fixed slot array in `.bss`.
    slots: [FlagSlot; SLOTS],
    /// Occupied slot count.
    used: AtomicU32,
    /// True while draining active helpers before clearing slots.
    draining: AtomicBool,
}

impl<const SLOTS: usize> FlagCache<SLOTS> {
    /// Empty flag cache table.
    pub(super) const fn new() -> Self {
        Self {
            slots: [const { FlagSlot::new() }; SLOTS],
            used: AtomicU32::new(0),
            draining: AtomicBool::new(false),
        }
    }

    /// Wait-free invalidation of `key` (called from `CHANGE_PARENT` / `Component::Cleanup`).
    #[inline]
    pub(super) fn invalidate(&self, key: usize) {
        if key == 0 {
            return;
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return;
        }
        let start = bucket_of(key, SLOTS);
        for probe in 0..TRIES {
            let slot = &self.slots[(start + probe) & (SLOTS - 1)];
            let k = slot.key.load(Acquire);
            if k == 0 {
                return;
            }
            if k == key {
                slot.state.fetch_or(DIRTY, Release);
                return;
            }
        }
    }

    /// Wait-free read of a clean, ABA-verified boolean flag for `(key, rid)`.
    #[inline]
    pub(super) fn read(&self, key: usize, rid: u64) -> Option<bool> {
        if key == 0 {
            return None;
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return None;
        }
        let start = bucket_of(key, SLOTS);
        for probe in 0..TRIES {
            let slot = &self.slots[(start + probe) & (SLOTS - 1)];
            let k = slot.key.load(Acquire);
            if k == 0 {
                return None;
            }
            if k != key {
                continue;
            }
            let st = slot.state.load(Acquire);
            if (st & (WRITING | DIRTY)) != 0 || (st & VALID) == 0 {
                return None;
            }
            if slot.rid.load(Acquire) != rid || slot.key.load(Acquire) != key {
                return None;
            }
            let recheck = slot.state.load(Acquire);
            if (recheck & (WRITING | DIRTY | VALID)) != VALID {
                return None;
            }
            return Some((st & 1) != 0);
        }
        None
    }

    /// Build or refresh the flag for `(key, rid)` by running `scan` inside `WRITING` so any concurrent
    /// `invalidate(key)` preserves `DIRTY`. Always returns `scan()`'s value.
    pub(super) fn build(&self, key: usize, rid: u64, scan: impl FnOnce() -> bool) -> bool {
        if key == 0 {
            return scan();
        }
        let _guard = stats::enter_table();
        if self.draining.load(SeqCst) {
            return scan();
        }
        let start = bucket_of(key, SLOTS);
        let mut target: Option<(usize, bool)> = None;
        for probe in 0..TRIES {
            let idx = (start + probe) & (SLOTS - 1);
            let k = self.slots[idx].key.load(Acquire);
            if k == key {
                target = Some((idx, false));
                break;
            }
            if k == 0 {
                target = Some((idx, true));
                break;
            }
        }
        let Some((idx, is_new)) = target else { return scan() };
        let slot = &self.slots[idx];
        let acquired = if is_new {
            slot.state.compare_exchange(0, WRITING, SeqCst, Relaxed).is_ok()
        } else {
            let cur = slot.state.load(Acquire);
            (cur & WRITING) == 0 && slot.state.compare_exchange(cur, WRITING, SeqCst, Relaxed).is_ok()
        };
        if !acquired {
            return scan();
        }
        if is_new {
            if slot.key.load(Acquire) != 0 {
                slot.state.fetch_and(!WRITING, Release);
                return scan();
            }
            slot.key.store(key, SeqCst);
            self.used.fetch_add(1, Relaxed);
        }
        let val = scan();
        slot.rid.store(rid, Release);
        let publish = VALID | u32::from(val);
        let _ = slot.state.fetch_update(Release, Relaxed, |s| Some((s & DIRTY) | publish));
        val
    }

    /// True when more than half of the slots are occupied.
    fn crowded(&self) -> bool {
        (self.used.load(Relaxed) as usize) >= SLOTS / 2
    }

    /// Frame thread between steps: drain and clear this table only once zero helpers hold a `TableGuard`.
    pub(super) fn try_sweep_crowded(&self) -> Sweep {
        if !self.draining.load(Relaxed) && !self.crowded() {
            return Sweep::NotNeeded;
        }
        self.try_forget()
    }

    /// Frame thread between steps (Resync / save load / gate stop): clear all flag slots once zero helpers
    /// hold a `TableGuard` (otherwise defer safely while `draining` remains true).
    pub(super) fn try_forget(&self) -> Sweep {
        self.draining.store(true, SeqCst);
        if stats::any_active() {
            return Sweep::Deferred;
        }
        for slot in &self.slots {
            slot.key.store(0, Relaxed);
            slot.rid.store(0, Relaxed);
            slot.state.store(0, Relaxed);
        }
        self.used.store(0, Relaxed);
        self.draining.store(false, Release);
        Sweep::Swept
    }
}

/// One recorded compare-mode difference (first 8 captured for `PERF_ENGINE`).
struct DiffEntry {
    /// List identifier (`1` Station, `2` Zone, `3` Ship/Def, `4` Positional, `5` Walkable, `6` Weapon 0b).
    list_id: AtomicU32,
    /// First differing index (or `u32::MAX` for length/presence mismatch).
    diff_idx: AtomicU32,
    /// Cached list length.
    cached_len: AtomicU32,
    /// Live list length.
    live_len: AtomicU32,
    /// Parent `RUNTIME_ID` (or container pointer for `Weapon_iter_0b`).
    parent_id: AtomicU64,
    /// Step number when recorded.
    step: AtomicU64,
    /// Differing cached pointer (or `0`).
    cached_ptr: AtomicU64,
    /// Differing live pointer (or `0`).
    live_ptr: AtomicU64,
}

impl DiffEntry {
    /// Empty entry for static initialization.
    const fn new() -> Self {
        Self {
            list_id: AtomicU32::new(0),
            diff_idx: AtomicU32::new(0),
            cached_len: AtomicU32::new(0),
            live_len: AtomicU32::new(0),
            parent_id: AtomicU64::new(0),
            step: AtomicU64::new(0),
            cached_ptr: AtomicU64::new(0),
            live_ptr: AtomicU64::new(0),
        }
    }
}

/// Global compare-mode mismatch latch and first-8-diff ring.
static WRONG_TOTAL: AtomicU64 = AtomicU64::new(0);
/// Number of diff slots claimed (`0..=DIFF_SLOTS`).
static DIFF_CLAIMED: AtomicU32 = AtomicU32::new(0);
/// Bitmask of diff slots fully written and ready to emit.
static DIFF_READY: AtomicU32 = AtomicU32::new(0);
/// First 8 compare-mode differences.
static DIFFS: [DiffEntry; DIFF_SLOTS] = [const { DiffEntry::new() }; DIFF_SLOTS];
/// Crowded (half-full) tables swept and discarded on the frame thread.
static CROWDED_SWEPT: AtomicU64 = AtomicU64::new(0);
/// Crowded table sweeps deferred because a helper held a `TableGuard`.
static CROWDED_DEFERRED: AtomicU64 = AtomicU64::new(0);

/// The step of the first walk with a change under it (0: none).
static LATE_FIRST: AtomicU64 = AtomicU64::new(0);
/// The step of the last one.
static LATE_LAST: AtomicU64 = AtomicU64::new(0);

/// The steps of the first and the last walk during which the parent's children changed.
pub(super) fn late_steps() -> (u64, u64) {
    (LATE_FIRST.load(Relaxed), LATE_LAST.load(Relaxed))
}

/// Account the outcome of a crowded-table sweep (`trim_if_crowded`, frame thread only).
pub(super) fn note_crowded_sweep(outcome: Sweep) {
    match outcome {
        Sweep::Swept => {
            CROWDED_SWEPT.fetch_add(1, Relaxed);
        }
        Sweep::Deferred => {
            CROWDED_DEFERRED.fetch_add(1, Relaxed);
        }
        Sweep::NotNeeded => {}
    }
}

/// Crowded-table sweep totals: `(swept, deferred)`.
pub(super) fn crowded_sweeps() -> (u64, u64) {
    (CROWDED_SWEPT.load(Relaxed), CROWDED_DEFERRED.load(Relaxed))
}

/// True once any compare-mode or spot-check mismatch has been detected (latches fail-closed).
#[inline(always)]
pub(super) fn wrong() -> bool {
    WRONG_TOTAL.load(Relaxed) != 0
}

/// Total recorded mismatches across all lists.
pub(super) fn wrong_total() -> u64 {
    WRONG_TOTAL.load(Relaxed)
}

/// Compare two filtered lists for exact pointer equality AND exact order; records diff on mismatch.
pub(super) fn verify_exact(list_id: u32, parent_id: u64, step: u64, cached: &[u64], live: &[u64]) -> bool {
    let common = cached.len().min(live.len());
    for i in 0..common {
        if cached[i] != live[i] {
            record_diff(list_id, parent_id, step, i as u32, cached.len(), live.len(), cached[i], live[i]);
            return false;
        }
    }
    if cached.len() != live.len() {
        let c_ptr = cached.get(common).copied().unwrap_or(0);
        let l_ptr = live.get(common).copied().unwrap_or(0);
        record_diff(list_id, parent_id, step, common as u32, cached.len(), live.len(), c_ptr, l_ptr);
        return false;
    }
    true
}

/// Record one mismatch and store it in the first-8 ring if a slot is available.
#[allow(clippy::too_many_arguments)]
pub(super) fn record_diff(
    list_id: u32,
    parent_id: u64,
    step: u64,
    diff_idx: u32,
    cached_len: usize,
    live_len: usize,
    cached_ptr: u64,
    live_ptr: u64,
) {
    WRONG_TOTAL.fetch_add(1, Relaxed);
    let slot = DIFF_CLAIMED.fetch_add(1, Relaxed) as usize;
    if slot < DIFF_SLOTS {
        let entry = &DIFFS[slot];
        entry.list_id.store(list_id, Relaxed);
        entry.diff_idx.store(diff_idx, Relaxed);
        entry.cached_len.store(cached_len as u32, Relaxed);
        entry.live_len.store(live_len as u32, Relaxed);
        entry.parent_id.store(parent_id, Relaxed);
        entry.step.store(step, Relaxed);
        entry.cached_ptr.store(cached_ptr, Relaxed);
        entry.live_ptr.store(live_ptr, Relaxed);
        DIFF_READY.fetch_or(1u32 << slot, Release);
    }
}

/// Emit first-8 diffs into `PERF_ENGINE` (`cc_d0=..` .. `cc_d7=..`) when any mismatch occurred.
pub(super) fn emit_diffs(row: &mut Row<'_>) {
    let ready = DIFF_READY.load(Acquire);
    if ready == 0 {
        return;
    }
    const KEYS: [&str; DIFF_SLOTS] = ["cc_d0", "cc_d1", "cc_d2", "cc_d3", "cc_d4", "cc_d5", "cc_d6", "cc_d7"];
    for (i, key) in KEYS.into_iter().enumerate() {
        if (ready >> i) & 1 == 0 {
            continue;
        }
        let e = &DIFFS[i];
        row.key(key);
        row.append_uint(e.list_id.load(Relaxed))
            .append_text(":")
            .append_hex_u64(e.parent_id.load(Relaxed))
            .append_text("@")
            .append_uint(e.diff_idx.load(Relaxed))
            .append_text(":")
            .append_uint(e.cached_len.load(Relaxed))
            .append_text("/")
            .append_uint(e.live_len.load(Relaxed))
            .append_text("=")
            .append_hex_u64(e.cached_ptr.load(Relaxed))
            .append_text("/")
            .append_hex_u64(e.live_ptr.load(Relaxed))
            .append_text("s")
            .append_u64(e.step.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::sync::{Mutex, MutexGuard, PoisonError};

    use super::*;

    /// The readers' marks count for all tables together: a test that holds one or needs none is alone.
    static ALONE: Mutex<()> = Mutex::new(());

    /// Wait until no other test of this file holds a mark.
    fn alone() -> MutexGuard<'static, ()> {
        ALONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cache stores, hits on matching RID, rejects ABA (mismatched RID), invalidates, and forgets cleanly.
    #[test]
    fn parent_cache_roundtrip_aba_and_invalidation() {
        let _alone = alone();
        static CACHE: ParentCache<64> = ParentCache::new();
        let read_pair = |list: &Pinned<'_>| {
            let mut out = [0u64; 4];
            for (i, dst) in out.iter_mut().take(list.len()).enumerate() {
                *dst = list.data.offset(i * size_of::<u64>()).load_plain::<u64>();
            }
            (list.len(), out)
        };
        let built = CACHE.build_and_visit(0x1000, 77, |w| w.push(0xaaaa) && w.push(0xbbbb), read_pair);
        assert_eq!(built, Some((2, [0xaaaa, 0xbbbb, 0, 0])));

        assert_eq!(CACHE.with_read(0x1000, 77, read_pair), Some((2, [0xaaaa, 0xbbbb, 0, 0])));
        // Reused address with a new RUNTIME_ID must miss (ABA guard).
        assert_eq!(CACHE.with_read(0x1000, 78, read_pair), None);

        // Wait-free invalidation marks DIRTY so reads miss until rebuilt.
        CACHE.invalidate(0x1000);
        assert_eq!(CACHE.with_read(0x1000, 77, read_pair), None);

        // Rebuild replaces contents cleanly.
        let rebuilt = CACHE.build_and_visit(0x1000, 77, |w| w.push(0xcccc), read_pair);
        assert_eq!(rebuilt, Some((1, [0xcccc, 0, 0, 0])));
        assert_eq!(CACHE.with_read(0x1000, 77, read_pair), Some((1, [0xcccc, 0, 0, 0])));

        // Forget frees buffers and leaves cache empty (Resync / new session).
        assert_eq!(CACHE.try_forget(), Sweep::Swept);
        assert_eq!(CACHE.with_read(0x1000, 77, read_pair), None);
    }

    /// Active reader mark defers sweep without freeing or clearing; sweep finishes once the mark drops.
    #[test]
    fn active_reader_mark_defers_table_sweep() {
        let _alone = alone();
        static CACHE: ParentCache<64> = ParentCache::new();
        let (swept_before, defer_before) = crowded_sweeps();
        assert_eq!(CACHE.build_and_visit(0x3000, 11, |w| w.push(0xdead), |list| list.len()), Some(1));
        {
            let _active = stats::enter_table();
            let outcome = CACHE.try_forget();
            assert_eq!(outcome, Sweep::Deferred);
            note_crowded_sweep(outcome);
            // Draining blocks new readers without touching already-held memory.
            assert_eq!(CACHE.with_read(0x3000, 11, |list| list.len()), None);
        }
        let outcome = CACHE.try_sweep_crowded();
        assert_eq!(outcome, Sweep::Swept);
        note_crowded_sweep(outcome);
        assert_eq!(CACHE.with_read(0x3000, 11, |list| list.len()), None);
        assert_eq!(crowded_sweeps(), (swept_before + 1, defer_before + 1));
    }

    /// A change while a list is walked is counted once, and the list is made anew for the next walk.
    #[test]
    fn a_change_under_the_walk_is_counted() {
        static CACHE: ParentCache<64> = ParentCache::new();
        let _alone = alone();
        let late = || {
            stats::roll_up();
            stats::total(stats::Metric::Late)
        };
        let before = late();
        assert_eq!(CACHE.build_and_visit(0x4000, 5, |w| w.push(0xa), |list| list.len()), Some(1));
        assert_eq!(CACHE.with_read(0x4000, 5, |list| list.len()), Some(1));
        assert_eq!(late(), before);
        let walk = |list: &Pinned<'_>| {
            CACHE.invalidate(0x4000);
            list.len()
        };
        assert_eq!(CACHE.with_read(0x4000, 5, walk), Some(1));
        assert_eq!(late(), before + 1);
        assert_eq!(CACHE.with_read(0x4000, 5, |list| list.len()), None);
        assert_eq!(CACHE.build_and_visit(0x4000, 5, |w| w.push(0xb), walk), Some(1));
        assert_eq!(late(), before + 2);
        assert_eq!(CACHE.try_forget(), Sweep::Swept);
    }

    /// A child that leaves its parent during the walk is not given out any more, one that stays is.
    #[test]
    fn a_child_that_left_is_not_read() {
        static CACHE: ParentCache<64> = ParentCache::new();
        let _alone = alone();
        let kids = [const { AtomicUsize::new(0) }; 2];
        kids[0].store(0xa0, Relaxed);
        kids[1].store(0xb0, Relaxed);
        let span = |at: usize, bytes: usize| (at, at + bytes);
        let (kids_at, kids_end) = span(kids.as_ptr() as usize, size_of_val(&kids));
        let bucket = [kids_at, kids_end, 0, 0];
        let (at, end) = span(bucket.as_ptr() as usize, size_of_val(&bucket));
        let container = [0, at, end, 0, 2];
        let mut parent = [0usize; 32];
        parent[x4::data::cam_cull::COMP_CHILDREN_OFFSET as usize / size_of::<usize>()] =
            container.as_ptr() as usize;
        let key = parent.as_ptr() as usize;
        let given = |list: &Pinned<'_>, i: usize| list.child(i).map(|(tag, child)| (tag, child.value()));
        let seen = CACHE.build_and_visit(
            key,
            7,
            |w| w.push(scan::pack_tagged(1, 0xa0)) && w.push(scan::pack_tagged(2, 0xb0)),
            |list| {
                let first = given(list, 0);
                CACHE.invalidate(key);
                kids[0].store(0xc0, Relaxed);
                (first, list.changed(), given(list, 0), given(list, 1))
            },
        );
        assert_eq!(seen, Some((Some((1, 0xa0)), true, None, Some((2, 0xb0)))));
        assert_eq!(CACHE.try_forget(), Sweep::Swept);
    }

    /// `verify_exact` detects both order swaps and length differences.
    #[test]
    fn verify_exact_checks_set_and_order() {
        assert!(verify_exact(1, 10, 1, &[1, 2, 3], &[1, 2, 3]));
        let before = wrong_total();
        assert!(!verify_exact(1, 10, 2, &[1, 3, 2], &[1, 2, 3]));
        assert!(!verify_exact(1, 10, 3, &[1, 2], &[1, 2, 3]));
        assert_eq!(wrong_total(), before + 2);
    }

    /// `FlagCache` hits, enforces RID ABA guard, invalidates wait-free, and clears on `try_forget`.
    #[test]
    fn flag_cache_roundtrip_aba_and_invalidation() {
        let _alone = alone();
        static FLAGS: FlagCache<64> = FlagCache::new();
        assert!(!FLAGS.build(0x2000, 99, || false));
        assert_eq!(FLAGS.read(0x2000, 99), Some(false));
        assert_eq!(FLAGS.read(0x2000, 100), None);
        FLAGS.invalidate(0x2000);
        assert_eq!(FLAGS.read(0x2000, 99), None);
        assert!(FLAGS.build(0x2000, 99, || true));
        assert_eq!(FLAGS.read(0x2000, 99), Some(true));
        assert_eq!(FLAGS.try_forget(), Sweep::Swept);
        assert_eq!(FLAGS.read(0x2000, 99), None);
    }
}
