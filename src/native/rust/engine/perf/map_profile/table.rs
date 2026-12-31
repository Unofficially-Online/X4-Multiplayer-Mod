//! Fixed-size, allocation-free sample table for `perf::map_profile`.
//!
//! Each entry stores one LuaJIT call-stack text (`f@lZ;`) scoped to a bucket (`OPEN` or `CLOSED`), its
//! cumulative sample count, and per-VM-state sample counts (`I`, `J`, `C`, `G`, `N`, other). All writes
//! occur under the module's single-writer spin gate so the callback never allocates or races with flushes.
use core::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

/// Bucket for samples taken while a fullscreen menu (such as the Map) is open.
pub(super) const BUCKET_OPEN: u8 = 1;
/// Bucket for samples taken while no fullscreen menu is open.
pub(super) const BUCKET_CLOSED: u8 = 2;

/// Number of LuaJIT VM state buckets: `I`, `J`, `C`, `G`, `N`, and other.
const VM_STATES: usize = 6;
/// Maximum distinct `(bucket, stack)` entries held in the static table (power of two).
const SLOTS: usize = 1024;
/// Maximum bytes kept per dumped LuaJIT call stack.
pub(super) const TEXT_LEN: usize = 192;

/// One aggregated stack entry in the open-addressed table.
#[derive(Clone, Copy)]
pub(super) struct Entry {
    /// FNV-1a hash of `(bucket, text[..len])`, non-zero when occupied.
    pub(super) hash: u64,
    /// Cumulative LuaJIT sample count.
    pub(super) samples: u64,
    /// Per-VM-state sample counts (`I`, `J`, `C`, `G`, `N`, other).
    pub(super) vm: [u64; VM_STATES],
    /// Bucket (`BUCKET_OPEN` or `BUCKET_CLOSED`), `0` when empty.
    pub(super) bucket: u8,
    /// Valid byte count in `text`.
    pub(super) len: u8,
    /// Truncated stack text (`f@lZ;`), ASCII/UTF-8 bytes from `luaJIT_profile_dumpstack`.
    pub(super) text: [u8; TEXT_LEN],
}

impl Entry {
    /// An empty slot.
    const fn empty() -> Self {
        Self { hash: 0, samples: 0, vm: [0; VM_STATES], bucket: 0, len: 0, text: [0; TEXT_LEN] }
    }
}

/// Global sample totals for one bucket (`OPEN` or `CLOSED`).
#[derive(Clone, Copy)]
pub(super) struct BucketTotals {
    /// Total samples recorded in this bucket.
    pub(super) samples: u64,
    /// Per-VM-state totals (`I`, `J`, `C`, `G`, `N`, other).
    pub(super) vm: [u64; VM_STATES],
}

impl BucketTotals {
    /// Zeroed totals.
    const fn zero() -> Self {
        Self { samples: 0, vm: [0; VM_STATES] }
    }
}

/// Static open-addressed sample table, serialized by `BUSY`.
static ENTRIES: Cell<[Entry; SLOTS]> = Cell::new([Entry::empty(); SLOTS]);
/// Per-bucket totals: index `0` is `BUCKET_OPEN`, index `1` is `BUCKET_CLOSED`.
static TOTALS: Cell<[BucketTotals; 2]> = Cell::new([BucketTotals::zero(); 2]);
/// Single-writer gate protecting `ENTRIES` and `TOTALS` between callback and flush.
static BUSY: AtomicBool = AtomicBool::new(false);
/// Samples dropped because the table was full or contended during a flush.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Occupied slot count in `ENTRIES`.
static USED: AtomicU64 = AtomicU64::new(0);

/// Map a LuaJIT `vmstate` character to an index in `0..VM_STATES`.
fn vm_index(vmstate: i32) -> usize {
    match u8::try_from(vmstate).unwrap_or(0) {
        b'I' => 0,
        b'J' => 1,
        b'C' => 2,
        b'G' => 3,
        b'N' => 4,
        _ => 5,
    }
}

/// FNV-1a 64-bit hash over `(bucket, stack)`, mapped away from `0`.
fn hash_key(bucket: u8, text: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ u64::from(bucket);
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    for &byte in text {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    if hash == 0 { 1 } else { hash }
}

/// Sanitize a stack byte for tab-separated output (tabs/newlines become spaces).
fn clean_byte(byte: u8) -> u8 {
    if byte < 0x20 || byte == 0x7f { b' ' } else { byte }
}

/// Record `samples` for `(bucket, vmstate, stack)`. Drops silently if contended or full.
pub(super) fn record(bucket: u8, vmstate: i32, samples: u64, raw: &[u8]) {
    if samples == 0 || (bucket != BUCKET_OPEN && bucket != BUCKET_CLOSED) {
        return;
    }
    if BUSY.compare_exchange(false, true, Acquire, Relaxed).is_err() {
        DROPPED.fetch_add(samples, Relaxed);
        return;
    }
    record_locked(bucket, vmstate, samples, raw);
    BUSY.store(false, Release);
}

/// Inner insertion while holding `BUSY`.
fn record_locked(bucket: u8, vmstate: i32, samples: u64, raw: &[u8]) {
    let vm = vm_index(vmstate);
    let bidx = usize::from(bucket - 1);
    let mut totals = TOTALS.at(bidx);
    totals.samples = totals.samples.saturating_add(samples);
    totals.vm[vm] = totals.vm[vm].saturating_add(samples);
    TOTALS.set_at(bidx, totals);

    let len = raw.len().min(TEXT_LEN);
    let mut clean = [0u8; TEXT_LEN];
    for (dst, &src) in clean.iter_mut().zip(raw.iter().take(len)) {
        *dst = clean_byte(src);
    }
    let slice = &clean[..len];
    let hash = hash_key(bucket, slice);
    let mask = SLOTS - 1;
    let start = (hash as usize) & mask;

    for probe in 0..SLOTS {
        let idx = (start + probe) & mask;
        let mut entry = ENTRIES.at(idx);
        if entry.hash == 0 {
            entry.hash = hash;
            entry.bucket = bucket;
            entry.len = len as u8;
            entry.samples = samples;
            entry.vm[vm] = samples;
            entry.text[..len].copy_from_slice(slice);
            ENTRIES.set_at(idx, entry);
            USED.fetch_add(1, Relaxed);
            return;
        }
        if entry.hash == hash
            && entry.bucket == bucket
            && usize::from(entry.len) == len
            && &entry.text[..len] == slice
        {
            entry.samples = entry.samples.saturating_add(samples);
            entry.vm[vm] = entry.vm[vm].saturating_add(samples);
            ENTRIES.set_at(idx, entry);
            return;
        }
    }
    DROPPED.fetch_add(samples, Relaxed);
}

/// Snapshot occupied entries sorted descending by sample count, plus per-bucket totals.
pub(super) fn snapshot<F: FnOnce([BucketTotals; 2], &[usize], &dyn Fn(usize) -> Entry)>(visit: F) {
    while BUSY.compare_exchange(false, true, Acquire, Relaxed).is_err() {
        core::hint::spin_loop();
    }
    let totals = [TOTALS.at(0), TOTALS.at(1)];
    let mut order = [0usize; SLOTS];
    let mut count = 0usize;
    for idx in 0..SLOTS {
        if ENTRIES.at(idx).hash != 0 {
            order[count] = idx;
            count += 1;
        }
    }
    // Insertion sort descending by sample count (N <= 1024, off the hot path).
    for i in 1..count {
        let key_idx = order[i];
        let key_samples = ENTRIES.at(key_idx).samples;
        let mut j = i;
        while j > 0 && ENTRIES.at(order[j - 1]).samples < key_samples {
            order[j] = order[j - 1];
            j -= 1;
        }
        order[j] = key_idx;
    }
    let read = |idx: usize| ENTRIES.at(idx);
    visit(totals, &order[..count], &read);
    BUSY.store(false, Release);
}

/// Cumulative dropped sample count.
pub(super) fn dropped() -> u64 {
    DROPPED.load(Relaxed)
}

/// Current number of distinct recorded stacks.
pub(super) fn used() -> u64 {
    USED.load(Relaxed)
}

/// Totals for `BUCKET_OPEN` and `BUCKET_CLOSED` without taking the flush lock (for status rows).
pub(super) fn bucket_totals() -> [BucketTotals; 2] {
    [TOTALS.at(0), TOTALS.at(1)]
}

/// Clear all entries and totals (unit tests).
#[cfg(test)]
fn clear() {
    while BUSY.compare_exchange(false, true, Acquire, Relaxed).is_err() {
        core::hint::spin_loop();
    }
    for idx in 0..SLOTS {
        ENTRIES.set_at(idx, Entry::empty());
    }
    TOTALS.set_at(0, BucketTotals::zero());
    TOTALS.set_at(1, BucketTotals::zero());
    USED.store(0, Relaxed);
    DROPPED.store(0, Relaxed);
    BUSY.store(false, Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Identical stacks aggregate, distinct buckets stay separate, and snapshots sort descending.
    #[test]
    fn aggregates_and_sorts_descending() {
        clear();
        record(BUCKET_OPEN, i32::from(b'I'), 3, b"onUpdate@menu_map.lua:100;");
        record(BUCKET_OPEN, i32::from(b'G'), 5, b"onUpdate@menu_map.lua:100;");
        record(BUCKET_OPEN, i32::from(b'C'), 12, b"refresh@menu_map.lua:420;\t");
        record(BUCKET_CLOSED, i32::from(b'N'), 2, b"onUpdate@menu_map.lua:100;");

        assert_eq!(used(), 3);
        assert_eq!(dropped(), 0);
        snapshot(|totals, order, read| {
            assert_eq!(totals[0].samples, 20);
            assert_eq!(totals[0].vm[0], 3);
            assert_eq!(totals[0].vm[2], 12);
            assert_eq!(totals[0].vm[3], 5);
            assert_eq!(totals[1].samples, 2);
            assert_eq!(order.len(), 3);
            let first = read(order[0]);
            let second = read(order[1]);
            let third = read(order[2]);
            assert_eq!(first.samples, 12);
            assert_eq!(&first.text[..usize::from(first.len)], b"refresh@menu_map.lua:420; ");
            assert_eq!(second.samples, 8);
            assert_eq!(second.bucket, BUCKET_OPEN);
            assert_eq!(third.samples, 2);
            assert_eq!(third.bucket, BUCKET_CLOSED);
        });
        clear();
    }
}
