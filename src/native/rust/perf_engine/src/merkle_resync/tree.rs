//! O(dirty) Sector Merkle Tree for sub-second lockstep divergence pinpointing.
//! Clean sectors retain their cached digest and are never rehashed; root hashing folds all sectors in index order.

use x4::lockstep;

/// Maximum number of sectors tracked in the default universe Merkle tree.
pub const MAX_SECTORS: usize = 256;

/// Domain separation salt for per-sector digests (ASCII "X4MRKSEC").
const SECTOR_DOMAIN: u64 = 0x5834_4d52_4b53_4543;
/// Domain separation salt for root-level folding (ASCII "X4MRKROO").
const ROOT_DOMAIN: u64 = 0x5834_4d52_4b52_4f4f;
/// Odd golden-ratio multiplier binding each sector digest to its canonical index.
const INDEX_SALT: u64 = 0x9e37_79b9_7f4a_7c15;

/// Compute the deterministic canonical digest of one sector from its sorted object hashes.
#[inline]
pub const fn hash_sector_slice(sector_idx: usize, object_hashes_sorted: &[u64]) -> u64 {
    if object_hashes_sorted.is_empty() {
        return 0;
    }
    let mut acc = lockstep::mix(SECTOR_DOMAIN ^ (sector_idx as u64));
    acc = lockstep::mix(acc ^ (object_hashes_sorted.len() as u64));
    let mut i = 0;
    while i < object_hashes_sorted.len() {
        acc = lockstep::mix(acc ^ object_hashes_sorted[i]);
        i += 1;
    }
    acc
}

/// Fold a slice of per-sector digests into a single canonical root digest in index order.
#[inline]
pub const fn hash_root_slice(digests: &[u64]) -> u64 {
    let mut acc = lockstep::mix(ROOT_DOMAIN ^ (digests.len() as u64));
    let mut i = 0;
    while i < digests.len() {
        let idx_tag = (i as u64).wrapping_add(1).wrapping_mul(INDEX_SALT);
        let leaf = lockstep::mix(digests[i] ^ idx_tag);
        acc = lockstep::mix(acc ^ leaf);
        i += 1;
    }
    acc
}

/// Fixed-capacity O(dirty) Merkle tree over `SECTORS` universe sectors.
#[derive(Clone)]
pub struct SectorMerkle<const SECTORS: usize = MAX_SECTORS> {
    /// Per-sector canonical digest (0 for an empty sector).
    digests: [u64; SECTORS],
    /// Per-sector object count included in the current digest.
    counts: [u32; SECTORS],
    /// Per-sector dirty flag (0 = clean, 1 = dirty awaiting rehash).
    dirty: [u8; SECTORS],
    /// Cached canonical root digest across all `SECTORS`.
    root: u64,
    /// True when any sector digest changed since `root` was last computed.
    root_dirty: bool,
    /// Cumulative number of sector rehashes performed on this tree.
    rehash_count: u64,
}

impl<const SECTORS: usize> SectorMerkle<SECTORS> {
    /// Create an empty sector Merkle tree with all sectors clean and zeroed.
    pub const fn new() -> Self {
        Self {
            digests: [0; SECTORS],
            counts: [0; SECTORS],
            dirty: [0; SECTORS],
            root: 0,
            root_dirty: true,
            rehash_count: 0,
        }
    }

    /// Clear all sector digests, counts, dirty flags, and cached root state.
    pub fn reset(&mut self) {
        self.digests.fill(0);
        self.counts.fill(0);
        self.dirty.fill(0);
        self.root = 0;
        self.root_dirty = true;
        self.rehash_count = 0;
    }

    /// Mark `sector_idx` dirty so the next incremental pass rehashes only modified sectors.
    pub fn mark_dirty(&mut self, sector_idx: usize) {
        if sector_idx < SECTORS {
            self.dirty[sector_idx] = 1;
        }
    }

    /// Return whether `sector_idx` is currently marked dirty.
    pub const fn is_dirty(&self, sector_idx: usize) -> bool {
        sector_idx < SECTORS && self.dirty[sector_idx] != 0
    }

    /// Count how many sectors currently have their dirty flag set.
    pub fn dirty_count(&self) -> usize {
        self.dirty.iter().filter(|&&flag| flag != 0).count()
    }

    /// Recompute `sector_idx`'s canonical digest from sorted object hashes and mark the root dirty.
    pub fn update_sector(&mut self, sector_idx: usize, object_hashes_sorted: &[u64]) -> u64 {
        if sector_idx >= SECTORS {
            return 0;
        }
        let digest = hash_sector_slice(sector_idx, object_hashes_sorted);
        self.digests[sector_idx] = digest;
        self.counts[sector_idx] = object_hashes_sorted.len().min(u32::MAX as usize) as u32;
        self.dirty[sector_idx] = 0;
        self.root_dirty = true;
        self.rehash_count = self.rehash_count.wrapping_add(1);
        digest
    }

    /// Rehash `sector_idx` only if its dirty flag is set; clean sectors are skipped untouched.
    pub fn update_if_dirty(&mut self, sector_idx: usize, object_hashes_sorted: &[u64]) -> bool {
        if !self.is_dirty(sector_idx) {
            return false;
        }
        self.update_sector(sector_idx, object_hashes_sorted);
        true
    }

    /// Return the canonical root digest over all sectors, recomputing only when dirty.
    pub fn root_hash(&mut self) -> u64 {
        if self.root_dirty {
            self.root = hash_root_slice(&self.digests);
            self.root_dirty = false;
        }
        self.root
    }

    /// Compute the canonical root digest without modifying the internal cache.
    pub const fn compute_root(&self) -> u64 {
        hash_root_slice(&self.digests)
    }

    /// Borrow the full array of per-sector digests for network exchange or comparison.
    pub const fn sector_digests(&self) -> &[u64; SECTORS] {
        &self.digests
    }

    /// Return the current digest of `sector_idx` (or 0 if out of range).
    pub const fn sector_digest(&self, sector_idx: usize) -> u64 {
        if sector_idx < SECTORS { self.digests[sector_idx] } else { 0 }
    }

    /// Return the recorded object count of `sector_idx` (or 0 if out of range).
    pub const fn sector_count(&self, sector_idx: usize) -> u32 {
        if sector_idx < SECTORS { self.counts[sector_idx] } else { 0 }
    }

    /// Return the total number of sector rehashes performed since creation or reset.
    pub const fn rehash_count(&self) -> u64 {
        self.rehash_count
    }

    /// Pinpoint diverging sector indices between `host` and `client_hashes`, writing into `out`.
    pub fn find_diverging_sectors(host: &Self, client_hashes: &[u64], out: &mut [u16]) -> usize {
        let mut found = 0usize;
        if out.is_empty() {
            return 0;
        }
        for (idx, &host_digest) in host.digests.iter().enumerate() {
            let client_digest = client_hashes.get(idx).copied().unwrap_or(0);
            if host_digest != client_digest {
                out[found] = idx as u16;
                found += 1;
                if found == out.len() {
                    break;
                }
            }
        }
        found
    }
}

impl<const SECTORS: usize> Default for SectorMerkle<SECTORS> {
    /// Construct an empty `SectorMerkle` tree.
    fn default() -> Self {
        Self::new()
    }
}
