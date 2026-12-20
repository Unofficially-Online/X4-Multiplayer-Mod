//! Double-buffered 3D sector spatial grid (`SpatialIndex`) with zero heap allocation.
//! Workers query frozen `Bank[N-1]` lock-free while the step barrier rebuilds `Bank[N]` and flips.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, float};

/// Default cubic cell edge length in meters (`4096.0` m).
pub(crate) const DEFAULT_CELL_SIZE: f64 = 4096.0;
/// Sentinel index terminating an intrusive bucket chain.
const EMPTY: u32 = u32::MAX;
/// Upper bound on grid cells walked before falling back to a direct linear bank scan.
const MAX_CELL_WALK: u64 = 4096;
/// Normalized diagonal coordinate `1 / sqrt(2)` for deterministic safe-position probes.
const INV_SQRT2: f64 = 0.707_106_781_186_547_5;
/// Normalized corner coordinate `1 / sqrt(3)` for deterministic safe-position probes.
const INV_SQRT3: f64 = 0.577_350_269_189_625_8;

/// Deterministic 26-direction unit lattice (6 axes, 12 edges, 8 corners) for `find_safe_pos`.
const PROBE_DIRS: [[f64; 3]; 26] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [INV_SQRT2, 0.0, INV_SQRT2],
    [INV_SQRT2, 0.0, -INV_SQRT2],
    [-INV_SQRT2, 0.0, INV_SQRT2],
    [-INV_SQRT2, 0.0, -INV_SQRT2],
    [INV_SQRT2, INV_SQRT2, 0.0],
    [INV_SQRT2, -INV_SQRT2, 0.0],
    [-INV_SQRT2, INV_SQRT2, 0.0],
    [-INV_SQRT2, -INV_SQRT2, 0.0],
    [0.0, INV_SQRT2, INV_SQRT2],
    [0.0, INV_SQRT2, -INV_SQRT2],
    [0.0, -INV_SQRT2, INV_SQRT2],
    [0.0, -INV_SQRT2, -INV_SQRT2],
    [INV_SQRT3, INV_SQRT3, INV_SQRT3],
    [INV_SQRT3, INV_SQRT3, -INV_SQRT3],
    [INV_SQRT3, -INV_SQRT3, INV_SQRT3],
    [INV_SQRT3, -INV_SQRT3, -INV_SQRT3],
    [-INV_SQRT3, INV_SQRT3, INV_SQRT3],
    [-INV_SQRT3, INV_SQRT3, -INV_SQRT3],
    [-INV_SQRT3, -INV_SQRT3, INV_SQRT3],
    [-INV_SQRT3, -INV_SQRT3, -INV_SQRT3],
];

/// One spatial entity stored in a bank of `SpatialIndex`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpatialEntity {
    /// Unique runtime ID of the entity.
    pub rid: u64,
    /// Sector identifier owning this entity.
    pub sector_id: u32,
    /// Bitmask of entity category flags (query `mask == 0` matches all entities).
    pub mask: u32,
    /// World/sector position `[x, y, z]` in meters.
    pub pos: [f64; 3],
    /// Entity bounding radius in meters (used by `find_safe_pos` clearance checks).
    pub radius: f64,
}

impl SpatialEntity {
    /// Zeroed placeholder entity for static array initialization.
    pub(crate) const EMPTY: Self = Self { rid: 0, sector_id: 0, mask: 0, pos: [0.0; 3], radius: 0.0 };
}

/// Internal bank slot pairing an entity with its exact quantized grid cell `(cx, cy, cz)`.
#[derive(Clone, Copy)]
struct SpatialSlot {
    /// Entity payload copied at step barrier rebuild.
    entity: SpatialEntity,
    /// Quantized cell coordinates stored to filter hash-bucket collisions exactly once.
    cell: [i64; 3],
}

impl SpatialSlot {
    /// Empty slot placeholder.
    const EMPTY: Self = Self { entity: SpatialEntity::EMPTY, cell: [0; 3] };
}

/// One static-capacity spatial grid bank (`Bank[0]` or `Bank[1]`).
struct SpatialBank<const MAX_ENTITIES: usize, const BUCKETS: usize> {
    /// Dense entity storage `[0..count)`.
    slots: Cell<[SpatialSlot; MAX_ENTITIES]>,
    /// Intrusive next-index chain for hash buckets (`EMPTY` terminates).
    next: Cell<[u32; MAX_ENTITIES]>,
    /// Bucket head indices (`EMPTY` means empty bucket).
    head: Cell<[u32; BUCKETS]>,
    /// Number of valid entities currently in this bank.
    count: Cell<usize>,
    /// Cell edge length in meters.
    cell_size: Cell<f64>,
    /// Reciprocal of `cell_size` for fast quantization.
    inv_cell_size: Cell<f64>,
    /// Largest entity bounding radius inserted into this bank.
    max_radius: Cell<f64>,
    /// Set when an insert exceeded `MAX_ENTITIES`.
    overflowed: Cell<bool>,
}

impl<const MAX_ENTITIES: usize, const BUCKETS: usize> SpatialBank<MAX_ENTITIES, BUCKETS> {
    /// Create an empty spatial bank with edge length `cell_size`.
    const fn new(cell_size: f64) -> Self {
        let size = if cell_size > 0.0 { cell_size } else { DEFAULT_CELL_SIZE };
        Self {
            slots: Cell::new([SpatialSlot::EMPTY; MAX_ENTITIES]),
            next: Cell::new([EMPTY; MAX_ENTITIES]),
            head: Cell::new([EMPTY; BUCKETS]),
            count: Cell::new(0),
            cell_size: Cell::new(size),
            inv_cell_size: Cell::new(1.0 / size),
            max_radius: Cell::new(0.0),
            overflowed: Cell::new(false),
        }
    }

    /// Clear bucket heads and counters before rebuilding this bank.
    fn clear(&self) {
        self.head.fill(EMPTY);
        self.count.set(0);
        self.max_radius.set(0.0);
        self.overflowed.set(false);
    }

    /// Insert one entity into this bank; returns `false` if capacity is exhausted or coordinates are non-finite.
    fn insert(&self, entity: SpatialEntity) -> bool {
        let idx = self.count.get();
        if idx >= MAX_ENTITIES || BUCKETS == 0 {
            self.overflowed.set(true);
            return false;
        }
        if !entity.pos[0].is_finite() || !entity.pos[1].is_finite() || !entity.pos[2].is_finite() {
            return false;
        }
        let inv = self.inv_cell_size.get();
        let cell = quantize(entity.pos, inv);
        let bucket = bucket_index(entity.sector_id, cell, BUCKETS);
        let prev_head = self.head.at(bucket);
        self.slots.set_at(idx, SpatialSlot { entity, cell });
        self.next.set_at(idx, prev_head);
        self.head.set_at(bucket, idx as u32);
        self.count.set(idx + 1);
        if entity.radius.is_finite() && entity.radius > self.max_radius.get() {
            self.max_radius.set(entity.radius);
        }
        true
    }
}

/// Double-buffered 3D sector spatial grid: frozen `Bank[N-1]` for lock-free reads, `Bank[N]` for rebuilds.
pub(crate) struct SpatialIndex<const MAX_ENTITIES: usize, const BUCKETS: usize> {
    /// Two static banks swapped atomically at the step barrier.
    banks: [SpatialBank<MAX_ENTITIES, BUCKETS>; 2],
    /// Active frozen read bank (`0` or `1`).
    read_bank: AtomicU32,
    /// Monotonic flip generation counter.
    generation: AtomicU64,
}

impl<const MAX_ENTITIES: usize, const BUCKETS: usize> SpatialIndex<MAX_ENTITIES, BUCKETS> {
    /// Construct a double-buffered spatial index with cell edge `cell_size` meters at compile time.
    pub(crate) const fn new(cell_size: f64) -> Self {
        Self {
            banks: [SpatialBank::new(cell_size), SpatialBank::new(cell_size)],
            read_bank: AtomicU32::new(0),
            generation: AtomicU64::new(0),
        }
    }

    /// Return the frozen read bank reference (`Bank[N-1]`).
    fn read_ref(&self) -> &SpatialBank<MAX_ENTITIES, BUCKETS> {
        &self.banks[(self.read_bank.load(Acquire) & 1) as usize]
    }

    /// Return the writable step-barrier bank reference (`Bank[N]`).
    fn write_ref(&self) -> &SpatialBank<MAX_ENTITIES, BUCKETS> {
        &self.banks[((self.read_bank.load(Acquire) ^ 1) & 1) as usize]
    }

    /// Clear the write bank (`Bank[N]`) at the start of a step-barrier rebuild.
    pub(crate) fn begin_write(&self) {
        self.write_ref().clear();
    }

    /// Insert one entity into the write bank (`Bank[N]`); returns `false` on overflow or non-finite coords.
    pub(crate) fn insert_write(&self, entity: SpatialEntity) -> bool {
        self.write_ref().insert(entity)
    }

    /// Rebuild the write bank (`Bank[N]`) from `entities`; returns the number of inserted entities.
    pub(crate) fn rebuild_write_bank(&self, entities: &[SpatialEntity]) -> usize {
        let bank = self.write_ref();
        bank.clear();
        let mut inserted = 0;
        for &entity in entities {
            if bank.insert(entity) {
                inserted += 1;
            }
        }
        inserted
    }

    /// Publish the rebuilt write bank as the new frozen read bank and return the new generation.
    pub(crate) fn flip(&self) -> u64 {
        let next_read = (self.read_bank.load(Relaxed) ^ 1) & 1;
        self.read_bank.store(next_read, Release);
        self.generation.fetch_add(1, Release).wrapping_add(1)
    }

    /// Current published generation counter.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Acquire)
    }

    /// Number of entities in the frozen read bank.
    pub(crate) fn read_count(&self) -> usize {
        self.read_ref().count.get()
    }

    /// Return `true` if the frozen read bank truncated entities due to `MAX_ENTITIES`.
    pub(crate) fn read_overflowed(&self) -> bool {
        self.read_ref().overflowed.get()
    }

    /// Configured cell edge length in meters.
    pub(crate) fn cell_size(&self) -> f64 {
        self.read_ref().cell_size.get()
    }

    /// Find entities in `sector_id` within `radius` of `center` matching `mask`, sorted by ascending `rid`.
    pub(crate) fn find_in_radius(
        &self,
        sector_id: u32,
        center: [f64; 3],
        radius: f64,
        mask: u32,
        out: &mut [u64],
    ) -> usize {
        if out.is_empty() || !valid_sphere(center, radius) {
            return 0;
        }
        let bank = self.read_ref();
        let count = bank.count.get();
        if count == 0 || BUCKETS == 0 {
            return 0;
        }
        let radius_sq = radius * radius;
        let mut found = 0usize;
        visit_candidates(bank, sector_id, center, radius, |entity| {
            if matches_mask(entity.mask, mask) && dist_sq(entity.pos, center) <= radius_sq {
                insert_sorted_rid(out, &mut found, entity.rid);
            }
            true
        });
        found
    }

    /// Count entities in `sector_id` within `radius` of `center` matching `mask` (`CountGravidarContacts`).
    pub(crate) fn count_contacts(&self, sector_id: u32, center: [f64; 3], radius: f64, mask: u32) -> u32 {
        if !valid_sphere(center, radius) {
            return 0;
        }
        let bank = self.read_ref();
        if bank.count.get() == 0 || BUCKETS == 0 {
            return 0;
        }
        let radius_sq = radius * radius;
        let mut total = 0u32;
        visit_candidates(bank, sector_id, center, radius, |entity| {
            if matches_mask(entity.mask, mask) && dist_sq(entity.pos, center) <= radius_sq {
                total = total.saturating_add(1);
            }
            true
        });
        total
    }

    /// Find a deterministic clearance-free position near `origin` within `max_radius` (`GetSafePos`).
    pub(crate) fn find_safe_pos(
        &self,
        sector_id: u32,
        origin: [f64; 3],
        clearance: f64,
        max_radius: f64,
    ) -> [f64; 3] {
        if !origin[0].is_finite() || !origin[1].is_finite() || !origin[2].is_finite() {
            return origin;
        }
        let bank = self.read_ref();
        let req_clearance = if clearance.is_finite() && clearance > 0.0 { clearance } else { 0.0 };
        if is_clear(bank, sector_id, origin, req_clearance) || !max_radius.is_finite() || max_radius <= 0.0 {
            return origin;
        }

        // Build deterministic shell radii: tight near-clearance rings followed by linear shells to max_radius.
        let mut shells = [0.0f64; 20];
        let mut shell_n = 0usize;
        let base_step = if req_clearance > 1.0 { req_clearance } else { max_radius * 0.0625 };
        for mult in [1.0, 2.0, 3.0, 4.0] {
            let r = base_step * mult;
            if r > 0.0 && r < max_radius {
                shells[shell_n] = r;
                shell_n += 1;
            }
        }
        let linear_steps = 16usize;
        for step in 1..=linear_steps {
            let r = max_radius * (step as f64 / linear_steps as f64);
            if r > 0.0 && shell_n < shells.len() {
                shells[shell_n] = r;
                shell_n += 1;
            }
        }
        sort_f64_slice(&mut shells[..shell_n]);

        let mut best_pos = origin;
        let mut best_margin = min_clearance_margin(bank, sector_id, origin, req_clearance);
        let mut prev_r = -1.0f64;
        for &r in &shells[..shell_n] {
            if (r - prev_r).abs() <= 1e-6 {
                continue;
            }
            prev_r = r;
            for dir in &PROBE_DIRS {
                let candidate = [origin[0] + dir[0] * r, origin[1] + dir[1] * r, origin[2] + dir[2] * r];
                if is_clear(bank, sector_id, candidate, req_clearance) {
                    return candidate;
                }
                let margin = min_clearance_margin(bank, sector_id, candidate, req_clearance);
                if margin > best_margin {
                    best_margin = margin;
                    best_pos = candidate;
                }
            }
        }
        best_pos
    }
}

/// Check that a sphere center is finite and radius is finite and non-negative.
fn valid_sphere(center: [f64; 3], radius: f64) -> bool {
    center[0].is_finite()
        && center[1].is_finite()
        && center[2].is_finite()
        && radius.is_finite()
        && radius >= 0.0
}

/// Return `true` when `entity_mask` matches `query_mask` (`0` matches all).
fn matches_mask(entity_mask: u32, query_mask: u32) -> bool {
    query_mask == 0 || (entity_mask & query_mask) != 0
}

/// Squared Euclidean distance between two 3D points.
fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

/// Quantize a world coordinate `[x, y, z]` into integer cell indices using `inv_cell_size`.
fn quantize(pos: [f64; 3], inv_cell_size: f64) -> [i64; 3] {
    [
        float::floor(pos[0] * inv_cell_size) as i64,
        float::floor(pos[1] * inv_cell_size) as i64,
        float::floor(pos[2] * inv_cell_size) as i64,
    ]
}

/// Deterministically hash `(sector_id, cx, cy, cz)` into a bucket index in `0..buckets`.
fn bucket_index(sector_id: u32, cell: [i64; 3], buckets: usize) -> usize {
    let mut h = u64::from(sector_id).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= (cell[0] as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = h.rotate_left(27) ^ (cell[1] as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h = h.rotate_left(31) ^ (cell[2] as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    (h as usize) % buckets
}

/// Visit every candidate entity in `sector_id` whose cell overlaps `center ± radius` exactly once.
fn visit_candidates<const MAX_ENTITIES: usize, const BUCKETS: usize>(
    bank: &SpatialBank<MAX_ENTITIES, BUCKETS>,
    sector_id: u32,
    center: [f64; 3],
    radius: f64,
    mut visit: impl FnMut(SpatialEntity) -> bool,
) {
    let count = bank.count.get();
    let inv = bank.inv_cell_size.get();
    let min_c = quantize([center[0] - radius, center[1] - radius, center[2] - radius], inv);
    let max_c = quantize([center[0] + radius, center[1] + radius, center[2] + radius], inv);
    let sx = (max_c[0].saturating_sub(min_c[0]) as u64).saturating_add(1);
    let sy = (max_c[1].saturating_sub(min_c[1]) as u64).saturating_add(1);
    let sz = (max_c[2].saturating_sub(min_c[2]) as u64).saturating_add(1);
    let cells = sx.saturating_mul(sy).saturating_mul(sz);

    if cells > MAX_CELL_WALK || cells > count as u64 {
        for i in 0..count {
            let slot = bank.slots.at(i);
            if slot.entity.sector_id == sector_id && !visit(slot.entity) {
                return;
            }
        }
        return;
    }

    for cx in min_c[0]..=max_c[0] {
        for cy in min_c[1]..=max_c[1] {
            for cz in min_c[2]..=max_c[2] {
                let cell = [cx, cy, cz];
                let mut idx = bank.head.at(bucket_index(sector_id, cell, BUCKETS));
                while idx != EMPTY {
                    let slot = bank.slots.at(idx as usize);
                    // Exact cell match eliminates duplicates when two query cells share a hash bucket.
                    if slot.entity.sector_id == sector_id && slot.cell == cell && !visit(slot.entity) {
                        return;
                    }
                    idx = bank.next.at(idx as usize);
                }
            }
        }
    }
}

/// Insert `rid` into bounded ascending-sorted slice `out[..*found]` for canonical deterministic output.
fn insert_sorted_rid(out: &mut [u64], found: &mut usize, rid: u64) {
    let cap = out.len();
    if *found < cap {
        let pos = out[..*found].partition_point(|&existing| existing < rid);
        out.copy_within(pos..*found, pos + 1);
        out[pos] = rid;
        *found += 1;
    } else if rid < out[cap - 1] {
        let pos = out.partition_point(|&existing| existing < rid);
        out.copy_within(pos..cap - 1, pos + 1);
        out[pos] = rid;
    }
}

/// Return `true` when `point` has at least `clearance + obstacle.radius` separation from every obstacle.
fn is_clear<const MAX_ENTITIES: usize, const BUCKETS: usize>(
    bank: &SpatialBank<MAX_ENTITIES, BUCKETS>,
    sector_id: u32,
    point: [f64; 3],
    clearance: f64,
) -> bool {
    let search_r = clearance + bank.max_radius.get();
    let mut clear = true;
    visit_candidates(bank, sector_id, point, search_r, |entity| {
        let obs_r = if entity.radius.is_finite() && entity.radius > 0.0 { entity.radius } else { 0.0 };
        let needed = clearance + obs_r;
        if dist_sq(entity.pos, point) < needed * needed {
            clear = false;
            return false;
        }
        true
    });
    clear
}

/// Compute the worst (minimum) signed clearance margin `dist_sq - (clearance + r)^2` at `point`.
fn min_clearance_margin<const MAX_ENTITIES: usize, const BUCKETS: usize>(
    bank: &SpatialBank<MAX_ENTITIES, BUCKETS>,
    sector_id: u32,
    point: [f64; 3],
    clearance: f64,
) -> f64 {
    let search_r = clearance + bank.max_radius.get();
    let mut worst = f64::INFINITY;
    visit_candidates(bank, sector_id, point, search_r, |entity| {
        let obs_r = if entity.radius.is_finite() && entity.radius > 0.0 { entity.radius } else { 0.0 };
        let needed = clearance + obs_r;
        let margin = dist_sq(entity.pos, point) - needed * needed;
        if margin < worst {
            worst = margin;
        }
        true
    });
    worst
}

/// Insertion-sort a small finite `f64` slice in ascending order.
fn sort_f64_slice(values: &mut [f64]) {
    for i in 1..values.len() {
        let key = values[i];
        let mut j = i;
        while j > 0 && values[j - 1] > key {
            values[j] = values[j - 1];
            j -= 1;
        }
        values[j] = key;
    }
}
