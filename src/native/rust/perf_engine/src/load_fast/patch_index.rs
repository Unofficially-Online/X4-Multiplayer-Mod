//! In-memory extension file-existence hash table (`PatchIndex`) eliminating repeated OS `stat()` probes.
//! Uses zero-allocation case-insensitive normalized path hashing with dual 64-bit fingerprints and verify mode.

/// Default slot count for production extension path catalogs (power of two; holds up to 12,288 paths at <=75% load).
pub const DEFAULT_PATCH_SLOTS: usize = 16_384;

/// FNV-1a 64-bit offset basis for the primary path fingerprint.
const FNV_OFFSET_A: u64 = 14_695_981_039_346_656_037;
/// FNV-1a 64-bit prime for the primary path fingerprint.
const FNV_PRIME_A: u64 = 1_099_511_628_211;
/// Secondary independent seed for collision-resistant double-hash verification.
const FNV_OFFSET_B: u64 = 11_400_714_819_323_198_485;
/// Secondary odd multiplier for the independent path fingerprint.
const FNV_PRIME_B: u64 = 7_046_029_254_386_353_131;

/// One open-addressed entry storing dual normalized path fingerprints (`hash_a == 0` marks an empty slot).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct PatchSlot {
    /// Primary FNV-1a 64-bit normalized path hash (never 0 when occupied).
    hash_a: u64,
    /// Secondary independent 64-bit normalized path fingerprint.
    hash_b: u64,
    /// Cached Windows `dwFileAttributes` (`0` when built from paths without attribute metadata).
    attrs: u32,
}

/// Telemetry counters reported by `PatchIndex`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PatchStats {
    /// Lookups that matched an indexed extension path.
    pub hits: u64,
    /// Lookups that proved the extension path does not exist.
    pub misses: u64,
    /// OS `stat()` / `GetFileAttributes` probes avoided by the index.
    pub saved_stats: u64,
    /// Discrepancies detected in verify mode against live OS `stat()` answers (must stay 0).
    pub v_mismatches: u64,
    /// Distinct normalized paths currently stored in the index.
    pub entries: u32,
    /// True if table capacity was exceeded during build (index fails closed to non-authoritative).
    pub overflowed: bool,
}

/// Fold one normalized path byte into a `(hash_a, hash_b)` pair.
fn fold_byte(hash_a: u64, hash_b: u64, byte: u8) -> (u64, u64) {
    let next_a = (hash_a ^ u64::from(byte)).wrapping_mul(FNV_PRIME_A);
    let next_b = (hash_b.rotate_left(7) ^ u64::from(byte)).wrapping_mul(FNV_PRIME_B);
    (next_a, next_b)
}

/// Normalize an ASCII byte: lowercase `A..=Z` and unify `\` to `/`.
fn norm_byte(byte: u8) -> u8 {
    match byte {
        b'\\' => b'/',
        b'A'..=b'Z' => byte + 32,
        other => other,
    }
}

/// Compute dual 64-bit case-insensitive normalized path fingerprints without heap allocation.
/// Normalizes `\` to `/`, strips leading `./` or `/` and trailing `/`, and collapses duplicate separators.
pub fn hash_norm_path_pair(path: &[u8]) -> (u64, u64) {
    let mut start = 0usize;
    let mut end = path.len();
    while end > start && (path[end - 1] == b'/' || path[end - 1] == b'\\') {
        end -= 1;
    }
    while start < end {
        let cur = norm_byte(path[start]);
        if cur == b'/' {
            start += 1;
        } else if cur == b'.' && start + 1 < end && norm_byte(path[start + 1]) == b'/' {
            start += 2;
        } else {
            break;
        }
    }

    let mut hash_a = FNV_OFFSET_A;
    let mut hash_b = FNV_OFFSET_B;
    let mut prev_slash = false;
    let mut idx = start;
    while idx < end {
        let ch = norm_byte(path[idx]);
        idx += 1;
        if ch == b'/' {
            if prev_slash {
                continue;
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
        (hash_a, hash_b) = fold_byte(hash_a, hash_b, ch);
    }

    if hash_a == 0 {
        hash_a = 1;
    }
    (hash_a, hash_b)
}

/// Compute the primary FNV-1a 64-bit case-insensitive normalized path hash.
pub fn hash_norm_path(path: &[u8]) -> u64 {
    hash_norm_path_pair(path).0
}

/// Fixed-capacity open-addressed extension file-existence table (`SLOTS` must be > 0).
pub struct PatchIndex<const SLOTS: usize> {
    /// Linearly probed hash table slots (`hash_a == 0` indicates an empty slot).
    slots: [PatchSlot; SLOTS],
    /// Number of occupied entries currently stored.
    len: usize,
    /// True once built without capacity overflow.
    sealed: bool,
    /// True if any insert could not fit within the safe 75% load ceiling.
    overflowed: bool,
    /// Cumulative index hits.
    hits: u64,
    /// Cumulative index misses.
    misses: u64,
    /// Cumulative OS filesystem probes bypassed via `exists`.
    saved_stats: u64,
    /// Cumulative verify-mode mismatches against OS `stat` answers.
    v_mismatches: u64,
}

impl<const SLOTS: usize> PatchIndex<SLOTS> {
    /// Create an empty, unsealed `PatchIndex`.
    pub const fn new() -> Self {
        Self {
            slots: [PatchSlot { hash_a: 0, hash_b: 0, attrs: 0 }; SLOTS],
            len: 0,
            sealed: false,
            overflowed: false,
            hits: 0,
            misses: 0,
            saved_stats: 0,
            v_mismatches: 0,
        }
    }

    /// Clear all stored paths, seal state, and counters.
    pub fn clear(&mut self) {
        let mut i = 0;
        while i < SLOTS {
            self.slots[i] = PatchSlot { hash_a: 0, hash_b: 0, attrs: 0 };
            i += 1;
        }
        self.len = 0;
        self.sealed = false;
        self.overflowed = false;
        self.hits = 0;
        self.misses = 0;
        self.saved_stats = 0;
        self.v_mismatches = 0;
    }

    /// Maximum safe occupancy keeping linear-probe chains short (75% of `SLOTS`, at least 1 when `SLOTS > 0`).
    const fn max_entries() -> usize {
        if SLOTS == 0 {
            0
        } else {
            let cap = (SLOTS * 3) / 4;
            if cap == 0 { 1 } else { cap }
        }
    }

    /// Insert one path with optional Windows `dwFileAttributes` (`0` = path-only); false on overflow.
    pub fn insert_with_attrs(&mut self, path: &[u8], attrs: u32) -> bool {
        if SLOTS == 0 {
            self.overflowed = true;
            self.sealed = false;
            return false;
        }
        let (hash_a, hash_b) = hash_norm_path_pair(path);
        let start = (hash_a as usize) % SLOTS;
        let mut step = 0;
        while step < SLOTS {
            let pos = (start + step) % SLOTS;
            let slot = self.slots[pos];
            if slot.hash_a == 0 {
                if self.len >= Self::max_entries() {
                    self.overflowed = true;
                    self.sealed = false;
                    return false;
                }
                self.slots[pos] = PatchSlot { hash_a, hash_b, attrs };
                self.len += 1;
                return true;
            }
            if slot.hash_a == hash_a && slot.hash_b == hash_b {
                if attrs != 0 {
                    self.slots[pos].attrs = attrs;
                }
                return true;
            }
            step += 1;
        }
        self.overflowed = true;
        self.sealed = false;
        false
    }

    /// Insert one path into the table; returns false and marks overflow if capacity is exhausted.
    pub fn insert(&mut self, path: &[u8]) -> bool {
        self.insert_with_attrs(path, 0)
    }

    /// Seal the index after incremental `insert_with_attrs` population (only authoritative if no overflow).
    pub fn seal(&mut self) {
        self.sealed = !self.overflowed;
    }

    /// Rebuild the index from a complete catalog slice of extension paths; returns distinct entry count.
    pub fn build_from_paths(&mut self, paths: &[&[u8]]) -> usize {
        self.clear();
        for path in paths {
            let _ = self.insert(path);
        }
        self.sealed = !self.overflowed;
        self.len
    }

    /// Query cached `dwFileAttributes` without mutating counters (`None` if absent, `Some(0)` if path-only).
    pub fn lookup_attrs(&self, path: &[u8]) -> Option<u32> {
        if SLOTS == 0 || self.len == 0 {
            return None;
        }
        let (hash_a, hash_b) = hash_norm_path_pair(path);
        let start = (hash_a as usize) % SLOTS;
        let mut step = 0;
        while step < SLOTS {
            let pos = (start + step) % SLOTS;
            let slot = self.slots[pos];
            if slot.hash_a == 0 {
                return None;
            }
            if slot.hash_a == hash_a && slot.hash_b == hash_b {
                return Some(slot.attrs);
            }
            step += 1;
        }
        None
    }

    /// Query path membership without mutating counters.
    pub fn contains(&self, path: &[u8]) -> bool {
        self.lookup_attrs(path).is_some()
    }

    /// Answer whether `norm_path` exists in the indexed extension catalog, accounting one saved OS `stat`.
    pub fn exists(&mut self, norm_path: &[u8]) -> bool {
        let found = self.contains(norm_path);
        if found {
            self.hits = self.hits.saturating_add(1);
        } else {
            self.misses = self.misses.saturating_add(1);
        }
        self.saved_stats = self.saved_stats.saturating_add(1);
        found
    }

    /// Compare the index answer against an actual OS `stat()` result in verify mode; returns true on parity.
    pub fn verify_against_os(&mut self, path: &[u8], os_exists: bool) -> bool {
        let indexed = self.contains(path);
        if indexed {
            self.hits = self.hits.saturating_add(1);
        } else {
            self.misses = self.misses.saturating_add(1);
        }
        if indexed != os_exists {
            self.v_mismatches = self.v_mismatches.saturating_add(1);
            return false;
        }
        true
    }

    /// Return true when the index is complete, did not overflow, and has zero verify mismatches.
    pub fn is_authoritative(&self) -> bool {
        self.sealed && !self.overflowed && self.v_mismatches == 0
    }

    /// Return the number of distinct normalized paths stored in the index.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Return true if no paths are currently indexed.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Snapshot current hit, miss, saved-stat, and verify-mismatch counters.
    pub fn stats(&self) -> PatchStats {
        PatchStats {
            hits: self.hits,
            misses: self.misses,
            saved_stats: self.saved_stats,
            v_mismatches: self.v_mismatches,
            entries: self.len as u32,
            overflowed: self.overflowed,
        }
    }
}

impl<const SLOTS: usize> Default for PatchIndex<SLOTS> {
    /// Construct an empty `PatchIndex`.
    fn default() -> Self {
        Self::new()
    }
}
