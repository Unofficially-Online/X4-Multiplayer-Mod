//! Exact O(1) 2-level hierarchical timing wheel for `perf/own_wakewheel`.
//! Level 0: 256 single-tick slots (1-tick granularity); Level 1: 256 coarse 256-tick buckets (65,536-tick horizon)
//! plus an overflow list for far-future wakes. 100% vanilla-exact wake tick; dormant entities are never touched.

/// Number of Level-0 single-tick slots (exact 1-tick granularity).
pub(crate) const L0_SLOTS: usize = 256;
/// Bitmask for Level-0 slot indexing (`tick & 255`).
const L0_MASK: u64 = (L0_SLOTS as u64) - 1;
/// Number of Level-1 coarse buckets (each spanning 256 ticks).
pub(crate) const L1_SLOTS: usize = 256;
/// Bitmask for Level-1 bucket indexing (`(tick >> 8) & 255`).
const L1_MASK: u64 = (L1_SLOTS as u64) - 1;
/// Combined Level-0 + Level-1 exact horizon in ticks (`256 * 256 = 65,536`).
pub(crate) const HORIZON_TICKS: u64 = (L0_SLOTS * L1_SLOTS) as u64;

/// Sentinel index for empty links or unoccupied hash buckets.
pub(crate) const NO_IDX: u32 = u32::MAX;
/// Tombstone marker in the open-addressed `entity_rid -> slot` table.
const TOMBSTONE: u32 = u32::MAX - 1;

/// Bucket level tag: node lives in Level 0 (`l0_head[bucket_slot]`).
const LEVEL_L0: u8 = 0;
/// Bucket level tag: node lives in Level 1 (`l1_head[bucket_slot]`).
const LEVEL_L1: u8 = 1;
/// Bucket level tag: node lives in the overflow list (`overflow_head`).
const LEVEL_OVERFLOW: u8 = 2;
/// Bucket level tag: pool slot is currently free.
const LEVEL_FREE: u8 = 255;

/// Default static runtime node capacity.
pub(crate) const RUNTIME_CAP: usize = 8192;
/// Default open-addressed hash table capacity (power of two >= 2 * `RUNTIME_CAP`).
pub(crate) const RUNTIME_HASH_CAP: usize = 16384;

/// One scheduled wake record returned in canonical ascending `entity_rid` order by `pop_due`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WakeEntry {
    /// Authoritative entity runtime ID.
    pub(crate) entity_rid: u64,
    /// Exact simulation tick on which this entity must wake.
    pub(crate) wake_tick: u64,
    /// Subsystem wake kind tag (script, AI order, build timer, etc.).
    pub(crate) kind: u16,
}

impl WakeEntry {
    /// Empty zero-initialized wake entry.
    pub(crate) const EMPTY: Self = Self { entity_rid: 0, wake_tick: 0, kind: 0 };
}

/// Mix an `entity_rid` into a well-distributed hash probe seed (pure integer).
#[inline]
const fn hash_rid(rid: u64) -> usize {
    let mut x = rid ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) as usize
}

/// Sort `entries` into canonical strictly ascending `entity_rid` order using in-place heapsort (zero alloc).
pub(crate) fn sort_by_entity_rid(entries: &mut [WakeEntry]) {
    let n = entries.len();
    if n < 2 {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_rid(entries, start, n);
    }
    for end in (1..n).rev() {
        entries.swap(0, end);
        sift_down_rid(entries, 0, end);
    }
}

/// Restore max-heap property by `(entity_rid, wake_tick, kind)` on `entries[0..end]`.
fn sift_down_rid(entries: &mut [WakeEntry], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if entries[largest].entity_rid < entries[left].entity_rid {
            largest = left;
        }
        let right = left + 1;
        if right < end && entries[largest].entity_rid < entries[right].entity_rid {
            largest = right;
        }
        if largest == root {
            break;
        }
        entries.swap(root, largest);
        root = largest;
    }
}

/// Exact O(1) 2-level hierarchical timing wheel (`zero heap allocation`, static `.bss` friendly).
#[derive(Clone, Copy)]
pub(crate) struct WakeWheel<const CAP: usize, const HASH_CAP: usize> {
    /// Current wheel cursor tick (all ticks `< current_tick` have already been drained).
    current_tick: u64,
    /// Number of currently scheduled dormant entities.
    active_count: usize,
    /// High-water mark of never-used pool slots (`0..=CAP`).
    pool_used: usize,
    /// Head of recycled free pool slot chain (`NO_IDX` when empty).
    free_head: u32,
    /// Level-0 single-tick doubly-linked bucket heads.
    l0_head: [u32; L0_SLOTS],
    /// Level-0 256-bit non-empty occupancy bitmap (`4 * 64 = 256`).
    l0_nonempty: [u64; 4],
    /// Level-1 coarse 256-tick doubly-linked bucket heads.
    l1_head: [u32; L1_SLOTS],
    /// Level-1 256-bit non-empty occupancy bitmap (`4 * 64 = 256`).
    l1_nonempty: [u64; 4],
    /// Doubly-linked overflow list head for wakes beyond `HORIZON_TICKS`.
    overflow_head: u32,
    /// Entity runtime IDs per pool slot.
    entity_rid: [u64; CAP],
    /// Exact wake tick per pool slot.
    wake_tick: [u64; CAP],
    /// Wake kind tag per pool slot.
    kind: [u16; CAP],
    /// Current bucket level (`LEVEL_L0`, `LEVEL_L1`, `LEVEL_OVERFLOW`, or `LEVEL_FREE`).
    bucket_level: [u8; CAP],
    /// Current slot index inside L0 or L1 (`0..=255`, or `0` for overflow).
    bucket_slot: [u8; CAP],
    /// Intrusive previous link inside current bucket.
    prev: [u32; CAP],
    /// Intrusive next link inside current bucket (or free-list link when free).
    next: [u32; CAP],
    /// Open-addressed hash table mapping `entity_rid -> pool_slot` for O(1) cancel and reschedule.
    hash_slots: [u32; HASH_CAP],
    /// Cumulative `schedule` calls accepted.
    scheduled_total: u64,
    /// Cumulative `cancel` calls that removed a live entry.
    cancelled_total: u64,
    /// Cumulative entries popped by `pop_due`.
    fired_total: u64,
    /// Cumulative L1/overflow cascades executed.
    cascades_total: u64,
    /// Cumulative capacity rejections when `CAP` or `HASH_CAP` was full.
    overflow_rejects: u64,
    /// Diagnostic counter of node visits during `pop_due` (proves dormant entities cost 0 touches/tick).
    nodes_touched: u64,
}

impl<const CAP: usize, const HASH_CAP: usize> WakeWheel<CAP, HASH_CAP> {
    /// Const-initialize an empty exact 2-level timing wheel at tick `0` in static `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            current_tick: 0,
            active_count: 0,
            pool_used: 0,
            free_head: NO_IDX,
            l0_head: [NO_IDX; L0_SLOTS],
            l0_nonempty: [0; 4],
            l1_head: [NO_IDX; L1_SLOTS],
            l1_nonempty: [0; 4],
            overflow_head: NO_IDX,
            entity_rid: [0; CAP],
            wake_tick: [0; CAP],
            kind: [0; CAP],
            bucket_level: [LEVEL_FREE; CAP],
            bucket_slot: [0; CAP],
            prev: [NO_IDX; CAP],
            next: [NO_IDX; CAP],
            hash_slots: [NO_IDX; HASH_CAP],
            scheduled_total: 0,
            cancelled_total: 0,
            fired_total: 0,
            cascades_total: 0,
            overflow_rejects: 0,
            nodes_touched: 0,
        }
    }

    /// Clear all scheduled wakes and reset cursor to `start_tick`.
    pub(crate) fn reset(&mut self, start_tick: u64) {
        self.current_tick = start_tick;
        self.active_count = 0;
        self.pool_used = 0;
        self.free_head = NO_IDX;
        self.l0_head = [NO_IDX; L0_SLOTS];
        self.l0_nonempty = [0; 4];
        self.l1_head = [NO_IDX; L1_SLOTS];
        self.l1_nonempty = [0; 4];
        self.overflow_head = NO_IDX;
        self.bucket_level = [LEVEL_FREE; CAP];
        self.hash_slots = [NO_IDX; HASH_CAP];
        self.scheduled_total = 0;
        self.cancelled_total = 0;
        self.fired_total = 0;
        self.cascades_total = 0;
        self.overflow_rejects = 0;
        self.nodes_touched = 0;
    }

    /// Current wheel cursor tick.
    #[allow(dead_code)]
    pub(crate) fn current_tick(&self) -> u64 {
        self.current_tick
    }

    /// Number of currently scheduled dormant entities.
    pub(crate) fn active_count(&self) -> usize {
        self.active_count
    }

    /// Cumulative scheduled wake operations accepted.
    pub(crate) fn scheduled_total(&self) -> u64 {
        self.scheduled_total
    }

    /// Cumulative cancelled wake operations.
    pub(crate) fn cancelled_total(&self) -> u64 {
        self.cancelled_total
    }

    /// Cumulative due wakes returned by `pop_due`.
    pub(crate) fn fired_total(&self) -> u64 {
        self.fired_total
    }

    /// Cumulative L1 and overflow cascade passes executed.
    pub(crate) fn cascades_total(&self) -> u64 {
        self.cascades_total
    }

    /// Cumulative capacity overflow rejections.
    pub(crate) fn overflow_rejects(&self) -> u64 {
        self.overflow_rejects
    }

    /// Total node visits performed during `pop_due` calls (excludes untouched dormant entities).
    #[allow(dead_code)]
    pub(crate) fn nodes_touched(&self) -> u64 {
        self.nodes_touched
    }

    /// Reset diagnostic `nodes_touched` counter without affecting scheduled state.
    #[allow(dead_code)]
    pub(crate) fn reset_touched(&mut self) {
        self.nodes_touched = 0;
    }

    /// Test whether Level-0 slot `slot` is non-empty in O(1) via occupancy bitmap.
    #[inline]
    fn l0_is_nonempty(&self, slot: usize) -> bool {
        (self.l0_nonempty[slot >> 6] & (1u64 << (slot & 63))) != 0
    }

    /// Update Level-0 occupancy bitmap bit for `slot`.
    #[inline]
    fn set_l0_bit(&mut self, slot: usize, nonempty: bool) {
        let mask = 1u64 << (slot & 63);
        if nonempty {
            self.l0_nonempty[slot >> 6] |= mask;
        } else {
            self.l0_nonempty[slot >> 6] &= !mask;
        }
    }

    /// Test whether Level-1 bucket `slot` is non-empty in O(1) via occupancy bitmap.
    #[inline]
    fn l1_is_nonempty(&self, slot: usize) -> bool {
        (self.l1_nonempty[slot >> 6] & (1u64 << (slot & 63))) != 0
    }

    /// Update Level-1 occupancy bitmap bit for `slot`.
    #[inline]
    fn set_l1_bit(&mut self, slot: usize, nonempty: bool) {
        let mask = 1u64 << (slot & 63);
        if nonempty {
            self.l1_nonempty[slot >> 6] |= mask;
        } else {
            self.l1_nonempty[slot >> 6] &= !mask;
        }
    }

    /// Locate `entity_rid` in the open-addressed hash table and return `(existing_pos, first_free_pos)`.
    fn find_hash_pos(&self, rid: u64) -> (Option<usize>, Option<usize>) {
        let mask = HASH_CAP - 1;
        let start = hash_rid(rid) & mask;
        let mut first_tomb = None;
        for step in 0..HASH_CAP {
            let pos = (start + step) & mask;
            let slot = self.hash_slots[pos];
            if slot == NO_IDX {
                return (None, first_tomb.or(Some(pos)));
            }
            if slot == TOMBSTONE {
                if first_tomb.is_none() {
                    first_tomb = Some(pos);
                }
                continue;
            }
            if self.entity_rid[slot as usize] == rid {
                return (Some(pos), None);
            }
        }
        (None, first_tomb)
    }

    /// Allocate one free pool index in O(1).
    fn alloc_node(&mut self) -> Option<usize> {
        if self.free_head != NO_IDX {
            let idx = self.free_head as usize;
            self.free_head = self.next[idx];
            return Some(idx);
        }
        if self.pool_used < CAP {
            let idx = self.pool_used;
            self.pool_used += 1;
            return Some(idx);
        }
        None
    }

    /// Return pool index `idx` to the O(1) free list.
    fn free_node(&mut self, idx: usize) {
        self.bucket_level[idx] = LEVEL_FREE;
        self.bucket_slot[idx] = 0;
        self.prev[idx] = NO_IDX;
        self.next[idx] = self.free_head;
        self.free_head = idx as u32;
    }

    /// Link pool node `idx` at the head of its target aligned-epoch bucket for `wake_tick`.
    fn link_node(&mut self, idx: usize, wake_tick: u64) {
        let cur = self.current_tick;
        if wake_tick <= cur {
            let slot = (cur & L0_MASK) as usize;
            self.link_l0(idx, slot);
        } else if (wake_tick >> 8) == (cur >> 8) {
            let slot = (wake_tick & L0_MASK) as usize;
            self.link_l0(idx, slot);
        } else if (wake_tick >> 16) == (cur >> 16) {
            let slot = ((wake_tick >> 8) & L1_MASK) as usize;
            self.link_l1(idx, slot);
        } else {
            self.link_overflow(idx);
        }
    }

    /// Push pool node `idx` onto the head of Level-0 slot `slot` in O(1).
    fn link_l0(&mut self, idx: usize, slot: usize) {
        let old = self.l0_head[slot];
        self.prev[idx] = NO_IDX;
        self.next[idx] = old;
        if old != NO_IDX {
            self.prev[old as usize] = idx as u32;
        }
        self.l0_head[slot] = idx as u32;
        self.bucket_level[idx] = LEVEL_L0;
        self.bucket_slot[idx] = slot as u8;
        self.set_l0_bit(slot, true);
    }

    /// Push pool node `idx` onto the head of Level-1 bucket `slot` in O(1).
    fn link_l1(&mut self, idx: usize, slot: usize) {
        let old = self.l1_head[slot];
        self.prev[idx] = NO_IDX;
        self.next[idx] = old;
        if old != NO_IDX {
            self.prev[old as usize] = idx as u32;
        }
        self.l1_head[slot] = idx as u32;
        self.bucket_level[idx] = LEVEL_L1;
        self.bucket_slot[idx] = slot as u8;
        self.set_l1_bit(slot, true);
    }

    /// Push pool node `idx` onto the head of the overflow list in O(1).
    fn link_overflow(&mut self, idx: usize) {
        let old = self.overflow_head;
        self.prev[idx] = NO_IDX;
        self.next[idx] = old;
        if old != NO_IDX {
            self.prev[old as usize] = idx as u32;
        }
        self.overflow_head = idx as u32;
        self.bucket_level[idx] = LEVEL_OVERFLOW;
        self.bucket_slot[idx] = 0;
    }

    /// Unlink pool node `idx` from whichever L0, L1, or overflow bucket it currently occupies in O(1).
    fn unlink_node(&mut self, idx: usize) {
        let prev = self.prev[idx];
        let next = self.next[idx];
        let level = self.bucket_level[idx];
        let slot = usize::from(self.bucket_slot[idx]);

        if prev != NO_IDX {
            self.next[prev as usize] = next;
        } else {
            match level {
                LEVEL_L0 => {
                    self.l0_head[slot] = next;
                    if next == NO_IDX {
                        self.set_l0_bit(slot, false);
                    }
                }
                LEVEL_L1 => {
                    self.l1_head[slot] = next;
                    if next == NO_IDX {
                        self.set_l1_bit(slot, false);
                    }
                }
                LEVEL_OVERFLOW => {
                    self.overflow_head = next;
                }
                _ => {}
            }
        }

        if next != NO_IDX {
            self.prev[next as usize] = prev;
        }
        self.prev[idx] = NO_IDX;
        self.next[idx] = NO_IDX;
    }

    /// Schedule (or reschedule) `entity_rid` for exact wake at `wake_tick` with `kind` in O(1).
    pub(crate) fn schedule(&mut self, entity_rid: u64, wake_tick: u64, kind: u16) -> bool {
        let (existing, free_pos) = self.find_hash_pos(entity_rid);
        if let Some(pos) = existing {
            let idx = self.hash_slots[pos] as usize;
            self.unlink_node(idx);
            self.wake_tick[idx] = wake_tick;
            self.kind[idx] = kind;
            self.link_node(idx, wake_tick);
            self.scheduled_total = self.scheduled_total.saturating_add(1);
            return true;
        }

        let Some(insert_pos) = free_pos else {
            self.overflow_rejects = self.overflow_rejects.saturating_add(1);
            return false;
        };
        let Some(idx) = self.alloc_node() else {
            self.overflow_rejects = self.overflow_rejects.saturating_add(1);
            return false;
        };

        self.entity_rid[idx] = entity_rid;
        self.wake_tick[idx] = wake_tick;
        self.kind[idx] = kind;
        self.hash_slots[insert_pos] = idx as u32;
        self.link_node(idx, wake_tick);
        self.active_count += 1;
        self.scheduled_total = self.scheduled_total.saturating_add(1);
        true
    }

    /// Cancel any pending wake for `entity_rid` in O(1); returns `true` if a live wake was removed.
    pub(crate) fn cancel(&mut self, entity_rid: u64) -> bool {
        let (Some(pos), _) = self.find_hash_pos(entity_rid) else {
            return false;
        };
        let idx = self.hash_slots[pos] as usize;
        self.hash_slots[pos] = TOMBSTONE;
        self.unlink_node(idx);
        self.free_node(idx);
        self.active_count = self.active_count.saturating_sub(1);
        self.cancelled_total = self.cancelled_total.saturating_add(1);
        true
    }

    /// Query the currently scheduled `WakeEntry` for `entity_rid` in O(1) without touching buckets.
    #[allow(dead_code)]
    pub(crate) fn lookup(&self, entity_rid: u64) -> Option<WakeEntry> {
        let (Some(pos), _) = self.find_hash_pos(entity_rid) else {
            return None;
        };
        let idx = self.hash_slots[pos] as usize;
        Some(WakeEntry {
            entity_rid: self.entity_rid[idx],
            wake_tick: self.wake_tick[idx],
            kind: self.kind[idx],
        })
    }

    /// Cascade all entries from Level-1 bucket `slot` down into exact Level-0 slots on a 256-tick boundary.
    fn cascade_l1(&mut self, slot: usize) {
        if !self.l1_is_nonempty(slot) {
            return;
        }
        let mut cursor = self.l1_head[slot];
        self.l1_head[slot] = NO_IDX;
        self.set_l1_bit(slot, false);
        self.cascades_total = self.cascades_total.saturating_add(1);

        while cursor != NO_IDX {
            let idx = cursor as usize;
            let next = self.next[idx];
            self.prev[idx] = NO_IDX;
            self.next[idx] = NO_IDX;
            self.nodes_touched = self.nodes_touched.saturating_add(1);
            let wt = self.wake_tick[idx];
            self.link_node(idx, wt);
            cursor = next;
        }
    }

    /// Re-bucket overflow entries onto L0/L1 on a 65,536-tick horizon boundary.
    fn cascade_overflow(&mut self) {
        if self.overflow_head == NO_IDX {
            return;
        }
        let mut cursor = self.overflow_head;
        self.overflow_head = NO_IDX;
        self.cascades_total = self.cascades_total.saturating_add(1);

        while cursor != NO_IDX {
            let idx = cursor as usize;
            let next = self.next[idx];
            self.prev[idx] = NO_IDX;
            self.next[idx] = NO_IDX;
            self.nodes_touched = self.nodes_touched.saturating_add(1);
            let wt = self.wake_tick[idx];
            self.link_node(idx, wt);
            cursor = next;
        }
    }

    /// Drain due entries from Level-0 slot `slot` into `out[*written..]`, keeping excess nodes linked if full.
    fn drain_l0_slot(&mut self, slot: usize, out: &mut [WakeEntry], written: &mut usize) {
        if !self.l0_is_nonempty(slot) {
            return;
        }
        while self.l0_head[slot] != NO_IDX && *written < out.len() {
            let idx = self.l0_head[slot] as usize;
            self.nodes_touched = self.nodes_touched.saturating_add(1);
            let rid = self.entity_rid[idx];
            let entry = WakeEntry { entity_rid: rid, wake_tick: self.wake_tick[idx], kind: self.kind[idx] };

            self.unlink_node(idx);
            if let (Some(pos), _) = self.find_hash_pos(rid) {
                self.hash_slots[pos] = TOMBSTONE;
            }
            self.free_node(idx);
            self.active_count = self.active_count.saturating_sub(1);
            self.fired_total = self.fired_total.saturating_add(1);

            out[*written] = entry;
            *written += 1;
        }
    }

    /// Advance to `current_tick` and pop all due wakes (`wake_tick <= current_tick`) in ascending `entity_rid` order.
    /// Dormant entities with `wake_tick > current_tick` are never touched in L1 cache.
    pub(crate) fn pop_due(&mut self, current_tick: u64, out: &mut [WakeEntry]) -> usize {
        if current_tick < self.current_tick || out.is_empty() {
            return 0;
        }
        let mut written = 0usize;

        // Drain any immediately due entries at the current cursor slot first.
        self.drain_l0_slot((self.current_tick & L0_MASK) as usize, out, &mut written);

        while self.current_tick < current_tick {
            self.current_tick += 1;
            if (self.current_tick & (HORIZON_TICKS - 1)) == 0 {
                self.cascade_overflow();
            }
            if (self.current_tick & L0_MASK) == 0 {
                self.cascade_l1(((self.current_tick >> 8) & L1_MASK) as usize);
            }
            self.drain_l0_slot((self.current_tick & L0_MASK) as usize, out, &mut written);
        }

        sort_by_entity_rid(&mut out[..written]);
        written
    }
}

/// Compare expected and actual canonical wake lists (`mode=1` shadow verify), returning exact mismatch count.
pub(crate) fn verify_due(expected: &[WakeEntry], actual: &[WakeEntry]) -> u32 {
    let common = expected.len().min(actual.len());
    let mut mismatches = expected.len().abs_diff(actual.len());
    for i in 0..common {
        if expected[i] != actual[i] {
            mismatches = mismatches.saturating_add(1);
        }
    }
    mismatches.min(u32::MAX as usize) as u32
}
