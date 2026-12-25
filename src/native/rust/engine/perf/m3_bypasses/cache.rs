//! Lock-free `#![no_std]` per-tick deterministic query cache for `m3_bypasses`.
//! Fixed-capacity 2-way set-associative atomic seqlock table with exact 320-bit key matching,
//! 64-byte cache-line-aligned slots, and O(1) invalidation on tick advance or mutation epoch bumps.
use core::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
    fence,
};

/// Number of sets in the global production cache (`2048 * 2 = 4096` entries, 256 KiB static BSS).
pub(super) const RUNTIME_SETS: usize = 2048;
/// Number of associative ways per cache set.
const WAYS: usize = 2;
/// Mask for the 48-bit tick portion packed into each entry's `stamp` word.
const TICK_MASK: u64 = (1u64 << 48) - 1;
/// Shift for the 16-bit invalidation epoch packed into the top of each entry's `stamp` word.
const EPOCH_SHIFT: u32 = 48;
/// Mask for the 16-bit invalidation epoch.
const EPOCH_MASK: u64 = 0xffff;
/// Canonical x86_64 user-mode pointer upper-byte guard (bits 56..64 must be zero).
pub(super) const PTR_HIGH_MASK: u64 = 0xff00_0000_0000_0000;
/// Exact byte size of one cache-line-aligned seqlock slot (`8 * 8 = 64` bytes).
#[cfg(test)]
pub(super) const SLOT_BYTES: usize = core::mem::size_of::<Slot>();

/// Query domain tag for `U::Zone::ContainsPosition` entries.
pub(super) const KIND_ZONE_CONTAINS: u8 = 1;
/// Query domain tag for `U::FactionClass::HasLicence` entries.
pub(super) const KIND_HAS_LICENCE: u8 = 2;

/// Exact 320-bit deterministic cache key (stored losslessly for zero hash-collision false hits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CacheKey {
    /// First key word (high byte carries query `kind`, low 56 bits carry primary object/pointer).
    pub(super) k0: u64,
    /// Second key word (packed coordinates or secondary object pointer).
    pub(super) k1: u64,
    /// Third key word (packed coordinates or licence type).
    pub(super) k2: u64,
    /// Fourth key word (TLS game-time bits or secondary tree structural hash).
    pub(super) k3: u64,
    /// Fifth key word (live zone transform/bounds hash or licence vector/node state hash).
    pub(super) k4: u64,
}

impl CacheKey {
    /// Construct an exact 320-bit key with query `kind` packed in the top byte of `k0`.
    #[inline]
    pub(super) const fn new(kind: u8, lo56: u64, k1: u64, k2: u64, k3: u64, k4: u64) -> Self {
        Self { k0: (kind as u64) << 56 | (lo56 & !PTR_HIGH_MASK), k1, k2, k3, k4 }
    }

    /// Mix all five key words via SplitMix64 finalizer rounds for uniform set selection.
    #[inline]
    fn hash(self) -> u64 {
        let mut h = splitmix64(self.k0 ^ 0x9e37_79b9_7f4a_7c15);
        h = splitmix64(h ^ self.k1.rotate_left(13));
        h = splitmix64(h ^ self.k2.rotate_left(29));
        h = splitmix64(h ^ self.k3.rotate_left(47));
        splitmix64(h ^ self.k4.rotate_left(7))
    }
}

/// Apply one SplitMix64 mixing step to `x`.
#[inline]
pub(super) const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Pack `(epoch, tick)` into a non-zero 64-bit stamp (`0` reserved for uninitialized slots).
#[inline]
pub(super) const fn pack_stamp(epoch: u64, tick: u64) -> u64 {
    let e = (epoch & EPOCH_MASK).wrapping_add(1) & EPOCH_MASK;
    let e_nz = if e == 0 { 1 } else { e };
    (e_nz << EPOCH_SHIFT) | (tick & TICK_MASK)
}

/// One 64-byte lock-free atomic seqlock slot storing an exact 320-bit key, stamp, and value.
#[repr(C, align(64))]
struct Slot {
    /// Seqlock generation counter (0 = empty, odd = writer active, even > 0 = published).
    seq: AtomicU64,
    /// Packed `(epoch, tick)` validity stamp for O(1) automatic invalidation.
    stamp: AtomicU64,
    /// Exact stored key word 0.
    k0: AtomicU64,
    /// Exact stored key word 1.
    k1: AtomicU64,
    /// Exact stored key word 2.
    k2: AtomicU64,
    /// Exact stored key word 3.
    k3: AtomicU64,
    /// Exact stored key word 4.
    k4: AtomicU64,
    /// Cached deterministic query result payload.
    val: AtomicU64,
}

impl Slot {
    /// Create an empty seqlock slot at compile time.
    const fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            stamp: AtomicU64::new(0),
            k0: AtomicU64::new(0),
            k1: AtomicU64::new(0),
            k2: AtomicU64::new(0),
            k3: AtomicU64::new(0),
            k4: AtomicU64::new(0),
            val: AtomicU64::new(0),
        }
    }

    /// Lock-free seqlock read; returns `Some(val)` only on exact `(stamp, key)` match with zero tearing.
    #[inline]
    fn read(&self, stamp: u64, key: CacheKey) -> Option<u64> {
        let s1 = self.seq.load(Acquire);
        if s1 == 0 || (s1 & 1) != 0 {
            return None;
        }
        let st = self.stamp.load(Relaxed);
        let k0 = self.k0.load(Relaxed);
        let k1 = self.k1.load(Relaxed);
        let k2 = self.k2.load(Relaxed);
        let k3 = self.k3.load(Relaxed);
        let k4 = self.k4.load(Relaxed);
        let val = self.val.load(Relaxed);
        fence(Acquire);
        if self.seq.load(Relaxed) != s1 {
            return None;
        }
        if st == stamp && k0 == key.k0 && k1 == key.k1 && k2 == key.k2 && k3 == key.k3 && k4 == key.k4 {
            Some(val)
        } else {
            None
        }
    }

    /// Non-blocking seqlock write; skips cleanly without spinning if another thread holds this slot.
    #[inline]
    fn try_write(&self, stamp: u64, key: CacheKey, val: u64) -> bool {
        let s = self.seq.load(Relaxed);
        if (s & 1) != 0 {
            return false;
        }
        if self.seq.compare_exchange(s, s.wrapping_add(1), Acquire, Relaxed).is_err() {
            return false;
        }
        self.stamp.store(stamp, Relaxed);
        self.k0.store(key.k0, Relaxed);
        self.k1.store(key.k1, Relaxed);
        self.k2.store(key.k2, Relaxed);
        self.k3.store(key.k3, Relaxed);
        self.k4.store(key.k4, Relaxed);
        self.val.store(val, Relaxed);
        self.seq.store(s.wrapping_add(2), Release);
        true
    }

    /// Return `true` when this slot is empty or belongs to a prior `(epoch, tick)` stamp.
    #[inline]
    fn is_stale(&self, stamp: u64) -> bool {
        let s = self.seq.load(Relaxed);
        s == 0 || ((s & 1) == 0 && self.stamp.load(Relaxed) != stamp)
    }
}

/// Fixed-capacity 2-way set-associative lock-free per-tick query cache (`SETS` must be power of two).
pub(super) struct QueryCache<const SETS: usize> {
    /// Two associative ways per set.
    sets: [[Slot; WAYS]; SETS],
    /// Monotonic invalidation epoch bumped on explicit `invalidate()` or teardown.
    epoch: AtomicU64,
    /// Last admitted simulation tick observed via `on_step`.
    last_tick: AtomicU64,
    /// Rotating replacement cursor for choosing a victim way when both ways are live.
    victim: AtomicU64,
}

impl<const SETS: usize> QueryCache<SETS> {
    /// Construct an empty per-tick query cache at compile time.
    pub(super) const fn new() -> Self {
        Self {
            sets: [const { [const { Slot::new() }; WAYS] }; SETS],
            epoch: AtomicU64::new(0),
            last_tick: AtomicU64::new(0),
            victim: AtomicU64::new(0),
        }
    }

    /// Return the current invalidation epoch.
    #[cfg(test)]
    #[inline]
    pub(super) fn epoch(&self) -> u64 {
        self.epoch.load(Acquire)
    }

    /// Advance the cache's tracked simulation tick at the start of an admitted step.
    #[inline]
    pub(super) fn on_step(&self, tick: u64) {
        let prev = self.last_tick.swap(tick, Release);
        if prev != 0 && tick <= prev {
            // Non-monotonic tick (reload or session restart): bump epoch so old stamps cannot collide.
            self.invalidate();
        }
    }

    /// Invalidate all cached entries in O(1) by advancing the global invalidation epoch.
    #[inline]
    pub(super) fn invalidate(&self) {
        self.epoch.fetch_add(1, Release);
    }

    /// Reset cache epoch and tracked tick on teardown.
    pub(super) fn reset(&self) {
        self.last_tick.store(0, Release);
        self.invalidate();
    }

    /// Look up `key` for simulation `tick`; returns `None` when `tick == 0` or absent/stale.
    #[inline]
    pub(super) fn lookup(&self, tick: u64, key: CacheKey) -> Option<u64> {
        if tick == 0 || SETS == 0 || (SETS & (SETS - 1)) != 0 {
            return None;
        }
        let stamp = pack_stamp(self.epoch.load(Acquire), tick);
        let idx = (key.hash() as usize) & (SETS - 1);
        let set = &self.sets[idx];
        if let Some(v) = set[0].read(stamp, key) {
            return Some(v);
        }
        set[1].read(stamp, key)
    }

    /// Store `(key, val)` for simulation `tick`; prefers empty/stale ways and never blocks on contention.
    #[inline]
    pub(super) fn insert(&self, tick: u64, key: CacheKey, val: u64) -> bool {
        if tick == 0 || SETS == 0 || (SETS & (SETS - 1)) != 0 {
            return false;
        }
        let stamp = pack_stamp(self.epoch.load(Acquire), tick);
        let idx = (key.hash() as usize) & (SETS - 1);
        let set = &self.sets[idx];
        // Update matching way in place if already present, otherwise pick a stale way, else rotate.
        if set[0].read(stamp, key).is_some() {
            return set[0].try_write(stamp, key, val);
        }
        if set[1].read(stamp, key).is_some() {
            return set[1].try_write(stamp, key, val);
        }
        if set[0].is_stale(stamp) {
            return set[0].try_write(stamp, key, val);
        }
        if set[1].is_stale(stamp) {
            return set[1].try_write(stamp, key, val);
        }
        let way = (self.victim.fetch_add(1, Relaxed) & 1) as usize;
        set[way].try_write(stamp, key, val)
    }
}

/// Global production per-tick deterministic query cache (`512` sets × `2` ways = `1024` entries).
pub(super) static CACHE: QueryCache<RUNTIME_SETS> = QueryCache::new();
