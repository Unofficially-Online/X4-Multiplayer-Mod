//! Incremental flat integer ware ledger for `perf/own_economy`.
//! Updated in O(1) on dock, production, and transfer events via an open-addressed `(station_rid, ware_id)` index
//! and per-ware intrusive doubly-linked lists, eliminating O(N) galaxy-wide scans in 100+ hour saves.

/// Sentinel index for empty links or unoccupied table slots.
pub(crate) const NO_SLOT: u32 = u32::MAX;
/// Tombstone marker in the open-addressed hash table so probe chains never break on removal.
const TOMBSTONE: u32 = u32::MAX - 1;

/// Maximum price tier (`1000` = peak scarcity / highest buy willingness; `0` = full stock / lowest sell ask).
pub(crate) const MAX_PRICE_TIER: u16 = 1000;
/// Neutral midpoint price tier used when `capacity == 0`.
pub(crate) const MID_PRICE_TIER: u16 = 500;

/// Default static runtime entry capacity.
pub(crate) const RUNTIME_CAP: usize = 4096;
/// Default open-addressed hash table size (power of two >= 2 * `RUNTIME_CAP`).
pub(crate) const RUNTIME_HASH_CAP: usize = 8192;
/// Default distinct ware bucket count for O(1) per-ware traversal.
pub(crate) const RUNTIME_WARES: usize = 128;

/// Public value snapshot of one station's integer ware ledger row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WareEntry {
    /// Authoritative station runtime ID.
    pub(crate) station_rid: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Ware type identifier.
    pub(crate) ware_id: u32,
    /// Current physical ware units in storage.
    pub(crate) stock: u32,
    /// Maximum physical storage capacity for this ware.
    pub(crate) capacity: u32,
    /// Units reserved by incoming buy deliveries.
    pub(crate) reserved_buy: u32,
    /// Units reserved by outgoing sell pickups.
    pub(crate) reserved_sell: u32,
    /// Monotone integer price tier (`0..=1000`, higher = scarcer / higher price).
    pub(crate) price_tier: u16,
}

impl WareEntry {
    /// Empty zero-initialized ware ledger entry.
    pub(crate) const EMPTY: Self = Self {
        station_rid: 0,
        sector_id: 0,
        ware_id: 0,
        stock: 0,
        capacity: 0,
        reserved_buy: 0,
        reserved_sell: 0,
        price_tier: MID_PRICE_TIER,
    };

    /// Free units available to sell after subtracting active sell reservations.
    #[inline]
    pub(crate) const fn available_sell(&self) -> u32 {
        self.stock.saturating_sub(self.reserved_sell)
    }

    /// Free storage space available to buy after accounting for current stock and buy reservations.
    #[inline]
    pub(crate) const fn available_buy(&self) -> u32 {
        self.capacity.saturating_sub(self.stock).saturating_sub(self.reserved_buy)
    }
}

/// Compute exact deterministic integer price tier (`0..=1000`) from projected stock fill ratio.
#[inline]
pub(crate) const fn compute_price_tier(
    stock: u32,
    capacity: u32,
    reserved_buy: u32,
    reserved_sell: u32,
) -> u16 {
    if capacity == 0 {
        return MID_PRICE_TIER;
    }
    let projected = stock.saturating_add(reserved_buy).saturating_sub(reserved_sell);
    let clamped = if projected > capacity { capacity } else { projected };
    let fill_permille = ((clamped as u64) * (MAX_PRICE_TIER as u64)) / (capacity as u64);
    MAX_PRICE_TIER - (fill_permille as u16)
}

/// Apply a signed `delta` to an unsigned `value` and clamp into `0..=limit`.
#[inline]
const fn apply_signed_clamp(value: u32, delta: i64, limit: u32) -> u32 {
    let sum = (value as i64).saturating_add(delta);
    if sum <= 0 {
        0
    } else if sum >= limit as i64 {
        limit
    } else {
        sum as u32
    }
}

/// Hash `(station_rid, ware_id)` into a well-distributed 64-bit probe seed (zero floating point).
#[inline]
const fn hash_key(station_rid: u64, ware_id: u32) -> usize {
    let mut x = station_rid ^ ((ware_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) as usize
}

/// Flat SoA integer ware ledger with O(1) dock/transfer updates and per-ware intrusive lists.
#[derive(Clone, Copy)]
pub(crate) struct WareLedger<const CAP: usize, const HASH_CAP: usize, const WARES: usize> {
    /// Active occupied entry count.
    active_count: usize,
    /// High-water mark of never-used pool slots (`0..=CAP`).
    pool_used: usize,
    /// Head of recycled slot free list (`NO_SLOT` when empty).
    free_head: u32,
    /// Cumulative O(1) upsert/transfer updates applied.
    update_count: u64,
    /// Cumulative failed inserts due to fixed capacity exhaustion.
    overflow_count: u64,
    /// Station runtime IDs per slot.
    station_rid: [u64; CAP],
    /// Containing sector IDs per slot.
    sector_id: [u32; CAP],
    /// Ware IDs per slot.
    ware_id: [u32; CAP],
    /// Current physical stock per slot.
    stock: [u32; CAP],
    /// Maximum capacity per slot.
    capacity: [u32; CAP],
    /// Incoming buy reservations per slot.
    reserved_buy: [u32; CAP],
    /// Outgoing sell reservations per slot.
    reserved_sell: [u32; CAP],
    /// Cached integer price tier (`0..=1000`) per slot.
    price_tier: [u16; CAP],
    /// Occupancy flag (`1` live, `0` free).
    live: [u8; CAP],
    /// Intrusive per-ware doubly-linked list previous pointer (or free-list link when unused).
    ware_prev: [u32; CAP],
    /// Intrusive per-ware doubly-linked list next pointer (or free-list link when unused).
    ware_next: [u32; CAP],
    /// Per-ware bucket list heads (`ware_id as usize % WARES`).
    ware_head: [u32; WARES],
    /// Open-addressed hash table mapping `(station_rid, ware_id)` to dense pool slot index.
    hash_slots: [u32; HASH_CAP],
}

impl<const CAP: usize, const HASH_CAP: usize, const WARES: usize> WareLedger<CAP, HASH_CAP, WARES> {
    /// Const-initialize an empty flat ware ledger in static `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            active_count: 0,
            pool_used: 0,
            free_head: NO_SLOT,
            update_count: 0,
            overflow_count: 0,
            station_rid: [0; CAP],
            sector_id: [0; CAP],
            ware_id: [0; CAP],
            stock: [0; CAP],
            capacity: [0; CAP],
            reserved_buy: [0; CAP],
            reserved_sell: [0; CAP],
            price_tier: [MID_PRICE_TIER; CAP],
            live: [0; CAP],
            ware_prev: [NO_SLOT; CAP],
            ware_next: [NO_SLOT; CAP],
            ware_head: [NO_SLOT; WARES],
            hash_slots: [NO_SLOT; HASH_CAP],
        }
    }

    /// Clear all entries and hash chains while preserving zero heap allocation.
    pub(crate) fn clear(&mut self) {
        self.active_count = 0;
        self.pool_used = 0;
        self.free_head = NO_SLOT;
        self.update_count = 0;
        self.overflow_count = 0;
        self.live = [0; CAP];
        self.ware_head = [NO_SLOT; WARES];
        self.hash_slots = [NO_SLOT; HASH_CAP];
    }

    /// Current active `(station_rid, ware_id)` entry count.
    pub(crate) fn len(&self) -> usize {
        self.active_count
    }

    /// Cumulative O(1) mutation updates recorded.
    pub(crate) fn updates(&self) -> u64 {
        self.update_count
    }

    /// Cumulative rejected inserts when fixed capacity was full.
    pub(crate) fn overflow(&self) -> u64 {
        self.overflow_count
    }

    /// Look up the hash table bucket holding `(station_rid, ware_id)` and the first reusable tombstone.
    fn find_hash_pos(&self, station_rid: u64, ware_id: u32) -> (Option<usize>, Option<usize>) {
        let mask = HASH_CAP - 1;
        let start = hash_key(station_rid, ware_id) & mask;
        let mut first_tomb = None;
        for step in 0..HASH_CAP {
            let pos = (start + step) & mask;
            let slot = self.hash_slots[pos];
            if slot == NO_SLOT {
                return (None, first_tomb.or(Some(pos)));
            }
            if slot == TOMBSTONE {
                if first_tomb.is_none() {
                    first_tomb = Some(pos);
                }
                continue;
            }
            let idx = slot as usize;
            if self.station_rid[idx] == station_rid && self.ware_id[idx] == ware_id {
                return (Some(pos), None);
            }
        }
        (None, first_tomb)
    }

    /// Allocate one slot index from the free list or pool bump pointer.
    fn alloc_slot(&mut self) -> Option<usize> {
        if self.free_head != NO_SLOT {
            let idx = self.free_head as usize;
            self.free_head = self.ware_next[idx];
            return Some(idx);
        }
        if self.pool_used < CAP {
            let idx = self.pool_used;
            self.pool_used += 1;
            return Some(idx);
        }
        None
    }

    /// Link pool slot `idx` at the head of its per-ware intrusive doubly-linked list.
    fn link_ware(&mut self, idx: usize, ware_id: u32) {
        let bucket = (ware_id as usize) % WARES;
        let old_head = self.ware_head[bucket];
        self.ware_prev[idx] = NO_SLOT;
        self.ware_next[idx] = old_head;
        if old_head != NO_SLOT {
            self.ware_prev[old_head as usize] = idx as u32;
        }
        self.ware_head[bucket] = idx as u32;
    }

    /// Unlink pool slot `idx` from its per-ware intrusive doubly-linked list in O(1).
    #[allow(dead_code)]
    fn unlink_ware(&mut self, idx: usize) {
        let bucket = (self.ware_id[idx] as usize) % WARES;
        let prev = self.ware_prev[idx];
        let next = self.ware_next[idx];
        if prev != NO_SLOT {
            self.ware_next[prev as usize] = next;
        } else {
            self.ware_head[bucket] = next;
        }
        if next != NO_SLOT {
            self.ware_prev[next as usize] = prev;
        }
        self.ware_prev[idx] = NO_SLOT;
        self.ware_next[idx] = NO_SLOT;
    }

    /// Snapshot pool slot `idx` into a `WareEntry`.
    #[inline]
    fn read_slot(&self, idx: usize) -> WareEntry {
        WareEntry {
            station_rid: self.station_rid[idx],
            sector_id: self.sector_id[idx],
            ware_id: self.ware_id[idx],
            stock: self.stock[idx],
            capacity: self.capacity[idx],
            reserved_buy: self.reserved_buy[idx],
            reserved_sell: self.reserved_sell[idx],
            price_tier: self.price_tier[idx],
        }
    }

    /// Insert or update a station ware entry in O(1), recomputing its integer `price_tier`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn upsert(
        &mut self,
        station_rid: u64,
        sector_id: u32,
        ware_id: u32,
        stock: u32,
        capacity: u32,
        reserved_buy: u32,
        reserved_sell: u32,
    ) -> Option<u32> {
        let clamped_stock = stock.min(capacity);
        let tier = compute_price_tier(clamped_stock, capacity, reserved_buy, reserved_sell);
        let (existing, free_pos) = self.find_hash_pos(station_rid, ware_id);
        if let Some(pos) = existing {
            let idx = self.hash_slots[pos] as usize;
            self.sector_id[idx] = sector_id;
            self.stock[idx] = clamped_stock;
            self.capacity[idx] = capacity;
            self.reserved_buy[idx] = reserved_buy;
            self.reserved_sell[idx] = reserved_sell;
            self.price_tier[idx] = tier;
            self.update_count = self.update_count.saturating_add(1);
            return Some(idx as u32);
        }

        let Some(insert_pos) = free_pos else {
            self.overflow_count = self.overflow_count.saturating_add(1);
            return None;
        };
        let Some(idx) = self.alloc_slot() else {
            self.overflow_count = self.overflow_count.saturating_add(1);
            return None;
        };

        self.station_rid[idx] = station_rid;
        self.sector_id[idx] = sector_id;
        self.ware_id[idx] = ware_id;
        self.stock[idx] = clamped_stock;
        self.capacity[idx] = capacity;
        self.reserved_buy[idx] = reserved_buy;
        self.reserved_sell[idx] = reserved_sell;
        self.price_tier[idx] = tier;
        self.live[idx] = 1;
        self.link_ware(idx, ware_id);
        self.hash_slots[insert_pos] = idx as u32;
        self.active_count += 1;
        self.update_count = self.update_count.saturating_add(1);
        Some(idx as u32)
    }

    /// Apply an O(1) dock, transfer, or production delta to `(station_rid, ware_id)` and refresh `price_tier`.
    pub(crate) fn apply_transfer(
        &mut self,
        station_rid: u64,
        ware_id: u32,
        delta_stock: i64,
        delta_res_buy: i64,
        delta_res_sell: i64,
    ) -> bool {
        let (Some(pos), _) = self.find_hash_pos(station_rid, ware_id) else {
            return false;
        };
        let idx = self.hash_slots[pos] as usize;
        let cap = self.capacity[idx];
        let next_stock = apply_signed_clamp(self.stock[idx], delta_stock, cap);
        let next_buy = apply_signed_clamp(self.reserved_buy[idx], delta_res_buy, cap);
        let next_sell = apply_signed_clamp(self.reserved_sell[idx], delta_res_sell, cap);
        self.stock[idx] = next_stock;
        self.reserved_buy[idx] = next_buy;
        self.reserved_sell[idx] = next_sell;
        self.price_tier[idx] = compute_price_tier(next_stock, cap, next_buy, next_sell);
        self.update_count = self.update_count.saturating_add(1);
        true
    }

    /// Remove `(station_rid, ware_id)` from the ledger in O(1) and recycle its pool slot.
    #[allow(dead_code)]
    pub(crate) fn remove(&mut self, station_rid: u64, ware_id: u32) -> bool {
        let (Some(pos), _) = self.find_hash_pos(station_rid, ware_id) else {
            return false;
        };
        let idx = self.hash_slots[pos] as usize;
        self.hash_slots[pos] = TOMBSTONE;
        self.unlink_ware(idx);
        self.live[idx] = 0;
        self.ware_next[idx] = self.free_head;
        self.free_head = idx as u32;
        self.active_count = self.active_count.saturating_sub(1);
        self.update_count = self.update_count.saturating_add(1);
        true
    }

    /// Fetch the current `WareEntry` for `(station_rid, ware_id)` in O(1).
    #[allow(dead_code)]
    pub(crate) fn get(&self, station_rid: u64, ware_id: u32) -> Option<WareEntry> {
        let (Some(pos), _) = self.find_hash_pos(station_rid, ware_id) else {
            return None;
        };
        Some(self.read_slot(self.hash_slots[pos] as usize))
    }

    /// Gather all entries for `ware_id` by traversing only its ware bucket (`O(K_ware)`), never the whole galaxy.
    pub(crate) fn collect_ware(&self, ware_id: u32, out: &mut [WareEntry]) -> usize {
        let bucket = (ware_id as usize) % WARES;
        let mut cursor = self.ware_head[bucket];
        let mut written = 0usize;
        while cursor != NO_SLOT && written < out.len() {
            let idx = cursor as usize;
            if self.live[idx] != 0 && self.ware_id[idx] == ware_id {
                out[written] = self.read_slot(idx);
                written += 1;
            }
            cursor = self.ware_next[idx];
        }
        written
    }

    /// Collect all distinct active `ware_id`s into `out` in ascending canonical order.
    pub(crate) fn collect_active_wares(&self, out: &mut [u32]) -> usize {
        let mut written = 0usize;
        for bucket in 0..WARES {
            let mut cursor = self.ware_head[bucket];
            while cursor != NO_SLOT {
                let idx = cursor as usize;
                let w = self.ware_id[idx];
                let mut seen = false;
                for &existing in out.iter().take(written) {
                    if existing == w {
                        seen = true;
                        break;
                    }
                }
                if !seen && written < out.len() {
                    out[written] = w;
                    written += 1;
                }
                cursor = self.ware_next[idx];
            }
        }
        // In-place insertion sort into strictly ascending `ware_id` order.
        for i in 1..written {
            let key = out[i];
            let mut j = i;
            while j > 0 && out[j - 1] > key {
                out[j] = out[j - 1];
                j -= 1;
            }
            out[j] = key;
        }
        written
    }
}
