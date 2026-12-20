//! Zero-heap 2-level hierarchical dirty-page bitmap tracker (Section 6 #5).
//! Supports software byte-range marking, hardware `MEM_WRITE_WATCH` batch ingestion, O(dirty) canonical
//! ascending drains via `trailing_zeros()`, and full-scan soundness verification against page hashes.

/// Standard Windows 4 KB page size tracked by each bitmap bit.
pub const PAGE_SIZE: usize = 4096;
/// Number of pages represented by one `u64` bitmap word.
pub const BITS_PER_WORD: usize = 64;
/// Number of level-1 summary words (64 words * 64 bits * 64 pages/leaf = 262,144 pages = 1 GiB).
pub const SUMMARY_WORDS: usize = 64;

/// Minimum leaf `WORDS` constant needed to cover `pages` pages.
pub const fn words_for_pages(pages: usize) -> usize {
    pages.div_ceil(BITS_PER_WORD)
}

/// Number of 4 KB pages required to span `bytes` bytes.
pub const fn pages_for_bytes(bytes: usize) -> usize {
    bytes.div_ceil(PAGE_SIZE)
}

/// Zero-heap 2-level hierarchical dirty-page tracker covering `PAGES` 4 KB pages in `WORDS` leaf `u64`s.
#[derive(Clone, Debug)]
pub struct DirtyTracker<const PAGES: usize, const WORDS: usize> {
    /// Level-1 summary bitmap: bit `w % 64` of `summary[w / 64]` is 1 iff `leaves[w] != 0`.
    summary: [u64; SUMMARY_WORDS],
    /// Level-0 leaf bitmap: bit `p % 64` of `leaves[p / 64]` is 1 iff page `p` is dirty.
    leaves: [u64; WORDS],
    /// Exact count of currently dirty pages in `0..PAGES`.
    dirty: usize,
    /// Monotonic generation incremented when a drain empties all dirty pages or `reset_all()` runs.
    epoch: u64,
}

impl<const PAGES: usize, const WORDS: usize> Default for DirtyTracker<PAGES, WORDS> {
    /// An initially clean dirty-page tracker at epoch 0.
    fn default() -> Self {
        Self::new()
    }
}

impl<const PAGES: usize, const WORDS: usize> DirtyTracker<PAGES, WORDS> {
    /// Compile-time check that `WORDS` covers `PAGES` and fits within `SUMMARY_WORDS * 64`.
    const VALID: () = {
        assert!(WORDS * BITS_PER_WORD >= PAGES, "DirtyTracker WORDS * 64 must cover PAGES");
        assert!(WORDS <= SUMMARY_WORDS * BITS_PER_WORD, "DirtyTracker WORDS exceeds SUMMARY_WORDS * 64");
    };

    /// Create an empty dirty-page tracker with zero dirty pages at epoch 0.
    pub const fn new() -> Self {
        let () = Self::VALID;
        Self { summary: [0; SUMMARY_WORDS], leaves: [0; WORDS], dirty: 0, epoch: 0 }
    }

    /// Total number of 4 KB pages covered by this tracker.
    pub const fn capacity_pages(&self) -> usize {
        PAGES
    }

    /// Number of currently dirty pages waiting to be drained.
    pub const fn dirty_count(&self) -> usize {
        self.dirty
    }

    /// Monotonic epoch incremented upon full drain completion or `reset_all()`.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// True when `page < PAGES` and its dirty bit is currently set.
    pub fn is_dirty(&self, page: usize) -> bool {
        if page >= PAGES {
            return false;
        }
        (self.leaves[page / BITS_PER_WORD] >> (page % BITS_PER_WORD)) & 1 != 0
    }

    /// Mark one page index dirty; returns true if it transitioned from clean to dirty.
    pub fn mark_page(&mut self, page: usize) -> bool {
        if page >= PAGES {
            return false;
        }
        let word = page / BITS_PER_WORD;
        let bit = 1u64 << (page % BITS_PER_WORD);
        let prev = self.leaves[word];
        if prev & bit != 0 {
            return false;
        }
        self.leaves[word] = prev | bit;
        self.summary[word / BITS_PER_WORD] |= 1u64 << (word % BITS_PER_WORD);
        self.dirty += 1;
        true
    }

    /// Mark every 4 KB page overlapping `[offset, offset + len)`; returns newly dirtied page count.
    pub fn mark_byte_range(&mut self, offset: usize, len: usize) -> usize {
        if len == 0 || PAGES == 0 {
            return 0;
        }
        let first_page = offset / PAGE_SIZE;
        if first_page >= PAGES {
            return 0;
        }
        let last_byte = offset.saturating_add(len - 1);
        let last_page = (last_byte / PAGE_SIZE).min(PAGES - 1);
        let first_word = first_page / BITS_PER_WORD;
        let last_word = last_page / BITS_PER_WORD;
        let mut newly_marked = 0usize;

        for word in first_word..=last_word {
            let lo = if word == first_word { first_page % BITS_PER_WORD } else { 0 };
            let hi = if word == last_word { last_page % BITS_PER_WORD } else { BITS_PER_WORD - 1 };
            let width = hi - lo + 1;
            let mask = if width == BITS_PER_WORD { u64::MAX } else { ((1u64 << width) - 1) << lo };
            let added = mask & !self.leaves[word];
            if added != 0 {
                self.leaves[word] |= added;
                self.summary[word / BITS_PER_WORD] |= 1u64 << (word % BITS_PER_WORD);
                newly_marked += added.count_ones() as usize;
            }
        }
        self.dirty += newly_marked;
        newly_marked
    }

    /// Ingest an unordered, possibly duplicated hardware `MEM_WRITE_WATCH` page-index batch; returns new dirty count.
    pub fn ingest_write_watch_pages(&mut self, page_indices: &[usize]) -> usize {
        let mut newly_marked = 0usize;
        for &page in page_indices {
            if self.mark_page(page) {
                newly_marked += 1;
            }
        }
        newly_marked
    }

    /// Convert raw `GetWriteWatch` virtual addresses relative to `base_addr` into dirty page bits; returns new count.
    pub fn ingest_write_watch_addresses(&mut self, base_addr: usize, page_addrs: &[usize]) -> usize {
        let mut newly_marked = 0usize;
        for &addr in page_addrs {
            if let Some(delta) = addr.checked_sub(base_addr)
                && self.mark_page(delta / PAGE_SIZE)
            {
                newly_marked += 1;
            }
        }
        newly_marked
    }

    /// Drain dirty page indices in strictly ascending canonical order into `out`, clearing drained bits in O(dirty).
    pub fn drain_dirty_pages(&mut self, out: &mut [usize]) -> usize {
        if out.is_empty() || self.dirty == 0 {
            return 0;
        }
        let mut written = 0usize;
        let summary_used = WORDS.div_ceil(BITS_PER_WORD);

        for s_idx in 0..summary_used {
            let mut s_word = self.summary[s_idx];
            while s_word != 0 {
                let s_bit = s_word.trailing_zeros() as usize;
                let word_idx = s_idx * BITS_PER_WORD + s_bit;
                let mut leaf = self.leaves[word_idx];
                while leaf != 0 {
                    if written == out.len() {
                        self.leaves[word_idx] = leaf;
                        self.dirty -= written;
                        return written;
                    }
                    let bit = leaf.trailing_zeros() as usize;
                    out[written] = word_idx * BITS_PER_WORD + bit;
                    written += 1;
                    leaf &= leaf - 1;
                }
                self.leaves[word_idx] = 0;
                self.summary[s_idx] &= !(1u64 << s_bit);
                s_word &= s_word - 1;
            }
        }

        self.dirty -= written;
        if self.dirty == 0 {
            self.epoch = self.epoch.wrapping_add(1);
        }
        written
    }

    /// Clear all dirty bits in O(dirty) and advance the epoch counter.
    pub fn reset_all(&mut self) {
        let summary_used = WORDS.div_ceil(BITS_PER_WORD);
        for s_idx in 0..summary_used {
            let mut s_word = self.summary[s_idx];
            while s_word != 0 {
                let s_bit = s_word.trailing_zeros() as usize;
                self.leaves[s_idx * BITS_PER_WORD + s_bit] = 0;
                s_word &= s_word - 1;
            }
            self.summary[s_idx] = 0;
        }
        self.dirty = 0;
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// Count pages whose hash changed (`prev_hashes[p] != curr_hashes[p]`) without a dirty bit (0 = sound).
    pub fn verify_against_full_scan(&self, prev_hashes: &[u64], curr_hashes: &[u64]) -> u32 {
        let count = prev_hashes.len().min(curr_hashes.len()).min(PAGES);
        let mut missed = 0u32;
        for page in 0..count {
            if prev_hashes[page] != curr_hashes[page] && !self.is_dirty(page) {
                missed = missed.saturating_add(1);
            }
        }
        missed
    }
}
