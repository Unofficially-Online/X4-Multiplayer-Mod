//! Pass-wide immutable 3D spatial hash grid for deterministic O(1)-cell battle avoidance queries.
//!
//! Built single-threaded once per pathing pass before `PHASE_GROUPS`, then queried concurrently read-only
//! by all pathing worker threads with zero locks, zero heap allocations, and zero refcount atomics.
use core::sync::atomic::{
    AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Cell;

use super::math::{
    AvoidanceContact, TOP_K, Transform, covered_by_probe, cpa_clearance, dot3, world_to_local,
};

/// Maximum active sectors indexed in one pass.
pub(crate) const MAX_SECTORS: usize = 8;
/// Maximum probes per sector covering ships whose radar spheres do not overlap (`<= 8`).
pub(crate) const MAX_PROBES_PER_SECTOR: usize = 8;
/// Maximum total probe coverage regions across all active sectors.
pub(crate) const MAX_PROBES: usize = MAX_SECTORS * MAX_PROBES_PER_SECTOR;
/// Maximum ancestor runtime IDs stored per contact (`0x3d8bf0` host/dock exclusion).
pub(crate) const MAX_ANCESTORS: usize = 6;
/// Maximum total unique obstacle entries (ships + non-ship obstacles of all sizes) across active sectors.
pub(crate) const MAX_ENTRIES: usize = 4096;
/// Maximum large obstacles (`radius >= BIG_RADIUS_M`) scanned directly at full range.
pub(crate) const MAX_BIG: usize = 256;
/// Power-of-two spatial hash bucket count.
pub(crate) const BUCKETS: usize = 1024;
/// Power-of-two open-addressed dedup table (`>= 2 * MAX_ENTRIES`) for O(1) `(ctx_id, runtime_id)` lookup.
const ID_SLOTS: usize = 8192;
/// Grid cell edge length in meters (3x3x3 neighborhood covers >= 2,000 m in every axis).
pub(crate) const CELL_SIZE: f32 = 2000.0;
/// Obstacles with `radius >= BIG_RADIUS_M` always live in the big-obstacle list (never missed by cells).
pub(crate) const BIG_RADIUS_M: f32 = 250.0;
/// Empty sentinel for `u16` index chains.
const NONE: u16 = u16::MAX;

/// Radar coverage sphere of one harvested probe ship in `ctx_id`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProbeCover {
    /// Context (sector) runtime ID.
    pub ctx_id: u64,
    /// Probe position in `ctx_id` space.
    pub pos: [f32; 4],
    /// Probe effective radar range (`radar_range * sensor_factor`) in meters.
    pub radar_range: f32,
}

impl ProbeCover {
    /// Empty const sentinel.
    pub(crate) const EMPTY: Self = Self { ctx_id: 0, pos: [0.0; 4], radar_range: 0.0 };
}

/// Result of attempting to insert one obstacle into `PassGrid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PushResult {
    /// Entry inserted cleanly.
    Inserted,
    /// `(ctx_id, runtime_id)` was already present (deduplicated across overlapping probes).
    Duplicate,
    /// Capacity (`MAX_ENTRIES`) exceeded — caller must count the drop and hand the whole step to X4.
    Full,
}

/// One sector-space obstacle indexed in `PassGrid` (ship or non-ship of any size `>= 0.0001 m`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridEntry {
    /// Context (sector/zone) runtime ID this transform lives in.
    pub ctx_id: u64,
    /// Deterministic portable key (`ids_table` for ships, geometric world-space key for non-ships).
    pub portable_key: u64,
    /// Component runtime ID written to `AvoidanceContact.id`.
    pub runtime_id: u64,
    /// Ancestor runtime IDs strictly below `ctx_id` (dock/carrier/station hierarchy for `0x3d8bf0` parity).
    pub ancestors: [u64; MAX_ANCESTORS],
    /// Sector/context-space transform.
    pub world_tf: Transform,
    /// Linear velocity in context space.
    pub lin_vel: [f32; 4],
    /// Angular velocity.
    pub ang_vel: [f32; 4],
    /// Bounding radius in meters.
    pub radius: f32,
    /// Ship size tier (`[macro + 0x1428]` for ships, `i32::MAX` for non-ships).
    pub size_tier: i32,
    /// Non-zero for ships, `0` for stations/asteroids/wrecks/laser towers/satellites/containers.
    pub is_ship: u8,
    /// Ship special/hostile flag (`AvoidanceContact.is_special`).
    pub is_special: u8,
}

impl GridEntry {
    /// Zeroed const entry for static table initialization.
    pub(crate) const EMPTY: Self = Self {
        ctx_id: 0,
        portable_key: 0,
        runtime_id: 0,
        ancestors: [0; MAX_ANCESTORS],
        world_tf: Transform { pos: [0.0; 4], r0: [0.0; 4], r1: [0.0; 4], r2: [0.0; 4] },
        lin_vel: [0.0; 4],
        ang_vel: [0.0; 4],
        radius: 0.0,
        size_tier: 0,
        is_ship: 0,
        is_special: 0,
    };

    /// True when `ship_id` is an ancestor of this entry (part of, or docked at, `ship_id`).
    #[inline]
    pub(crate) fn has_ancestor(&self, ship_id: u64) -> bool {
        if ship_id == 0 {
            return false;
        }
        for &anc in &self.ancestors {
            if anc == 0 {
                return false;
            }
            if anc == ship_id {
                return true;
            }
        }
        false
    }
}

/// Ranked candidate used during top-`K` selection.
#[derive(Clone, Copy)]
struct Candidate {
    /// Index in `PassGrid::entries`.
    idx: u16,
    /// CPA clearance over the next 6 s (smaller = higher threat).
    clearance: f32,
    /// Deterministic tie-break key.
    portable_key: u64,
}

impl Candidate {
    /// Strict total order: smaller clearance first, then smaller `portable_key`.
    #[inline]
    fn better_than(&self, other: &Self) -> bool {
        match self.clearance.total_cmp(&other.clearance) {
            core::cmp::Ordering::Less => true,
            core::cmp::Ordering::Greater => false,
            core::cmp::Ordering::Equal => self.portable_key < other.portable_key,
        }
    }
}

/// Output of one deterministic `PassGrid::query` call.
pub(crate) struct QueryOut {
    /// Top `count` contacts transformed into the ship's local frame, sorted by `portable_key`.
    pub contacts: [AvoidanceContact; TOP_K],
    /// Number of valid entries in `contacts` (`0..=TOP_K`).
    pub count: usize,
    /// Minimum CPA clearance observed across returned contacts (`f32::INFINITY` when `count == 0`).
    pub min_clearance: f32,
}

/// Quantize a world coordinate to an integer cell index (`floor(v / CELL_SIZE)`).
#[inline]
fn cell_coord(v: f32) -> i32 {
    let q = v / CELL_SIZE;
    let i = x4::float::to_i32_c(f64::from(q));
    if (i as f32) > q { i - 1 } else { i }
}

/// Deterministic spatial hash mixing `(ctx_id, cx, cy, cz)` into `0..BUCKETS`.
#[inline]
fn cell_bucket(ctx_id: u64, cx: i32, cy: i32, cz: i32) -> usize {
    let mut h = ctx_id.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= (cx as u32 as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    h ^= (cy as u32 as u64).wrapping_mul(0x2545_f491_4f6c_dd1d);
    h ^= (cz as u32 as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 32)) as usize) & (BUCKETS - 1)
}

/// Hash `(ctx_id, runtime_id)` into `0..ID_SLOTS` for O(1) dedup and containment checks.
#[inline]
fn id_slot(ctx_id: u64, runtime_id: u64) -> usize {
    let mut h = ctx_id.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= runtime_id.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) as usize) & (ID_SLOTS - 1)
}

/// Flat zero-allocation pass-wide spatial grid (`Sync` via `x4::Cell`; written single-threaded in
/// `on_pass_begin`, read-only across worker threads during `PHASE_GROUPS`).
pub(crate) struct PassGrid {
    /// Active indexed contexts (`0..sector_count`).
    sectors: Cell<[u64; MAX_SECTORS]>,
    /// Number of indexed sectors in this pass.
    sector_count: AtomicUsize,
    /// Harvested probe radar spheres (`0..probe_count`).
    probes: Cell<[ProbeCover; MAX_PROBES]>,
    /// Number of registered probes in this pass.
    probe_count: AtomicUsize,
    /// Flat obstacle table (`0..entry_count`), sorted by `(ctx_id, portable_key)` at `finalize`.
    entries: Cell<[GridEntry; MAX_ENTRIES]>,
    /// Number of valid entries in `entries`.
    entry_count: AtomicUsize,
    /// Open-addressed index mapping `(ctx_id, runtime_id)` -> `entries` index (`NONE` = empty).
    id_index: Cell<[u16; ID_SLOTS]>,
    /// Head index of each spatial hash bucket (`NONE` = empty).
    bucket_head: Cell<[u16; BUCKETS]>,
    /// Intrusive next pointer per entry in `entries`.
    next_in_bucket: Cell<[u16; MAX_ENTRIES]>,
    /// Indices of large obstacles (`radius >= BIG_RADIUS_M`) scanned directly at full range.
    big: Cell<[u16; MAX_BIG]>,
    /// Number of entries in `big`.
    big_count: AtomicUsize,
}

impl PassGrid {
    /// Empty const grid for static storage.
    pub(crate) const fn new() -> Self {
        Self {
            sectors: Cell::new([0; MAX_SECTORS]),
            sector_count: AtomicUsize::new(0),
            probes: Cell::new([ProbeCover::EMPTY; MAX_PROBES]),
            probe_count: AtomicUsize::new(0),
            entries: Cell::new([GridEntry::EMPTY; MAX_ENTRIES]),
            entry_count: AtomicUsize::new(0),
            id_index: Cell::new([NONE; ID_SLOTS]),
            bucket_head: Cell::new([NONE; BUCKETS]),
            next_in_bucket: Cell::new([NONE; MAX_ENTRIES]),
            big: Cell::new([NONE; MAX_BIG]),
            big_count: AtomicUsize::new(0),
        }
    }

    /// Clear all entries before populating a new pass (single-threaded on pathing thread).
    pub(crate) fn clear(&self) {
        self.sector_count.store(0, Relaxed);
        self.probe_count.store(0, Relaxed);
        self.entry_count.store(0, Relaxed);
        self.big_count.store(0, Relaxed);
        self.id_index.fill(NONE);
        self.bucket_head.fill(NONE);
    }

    /// Register `ctx_id` as an indexed sector; returns `false` if `MAX_SECTORS` is full.
    pub(crate) fn register_sector(&self, ctx_id: u64) -> bool {
        let n = self.sector_count.load(Relaxed);
        for i in 0..n {
            if self.sectors.at(i) == ctx_id {
                return true;
            }
        }
        if n >= MAX_SECTORS {
            return false;
        }
        self.sectors.set_at(n, ctx_id);
        self.sector_count.store(n + 1, Relaxed);
        true
    }

    /// Register one harvested probe's radar sphere for runtime coverage checks.
    pub(crate) fn register_probe(&self, cover: ProbeCover) -> bool {
        let n = self.probe_count.load(Relaxed);
        if n >= MAX_PROBES {
            return false;
        }
        self.probes.set_at(n, cover);
        self.probe_count.store(n + 1, Relaxed);
        true
    }

    /// True when `ctx_id` was indexed in this pass.
    #[inline]
    pub(crate) fn has_sector(&self, ctx_id: u64) -> bool {
        let n = self.sector_count.load(Acquire);
        for i in 0..n {
            if self.sectors.at(i) == ctx_id {
                return true;
            }
        }
        false
    }

    /// True when at least one harvested probe in `ctx_id` fully covers `(ship_pos, r_query)`.
    #[inline]
    pub(crate) fn is_covered(&self, ctx_id: u64, ship_pos: [f32; 4], r_query: f32) -> bool {
        let n = self.probe_count.load(Acquire);
        for i in 0..n {
            let p = self.probes.at(i);
            if p.ctx_id == ctx_id && covered_by_probe(ship_pos, r_query, p.pos, p.radar_range) {
                return true;
            }
        }
        false
    }

    /// True when `(ctx_id, runtime_id)` is present in the grid (O(1) via `id_index`).
    #[inline]
    pub(crate) fn contains_id(&self, ctx_id: u64, runtime_id: u64) -> bool {
        let mut s = id_slot(ctx_id, runtime_id);
        for _ in 0..ID_SLOTS {
            let idx = self.id_index.at(s);
            if idx == NONE {
                return false;
            }
            let e = self.entries.at(usize::from(idx));
            if e.ctx_id == ctx_id && e.runtime_id == runtime_id {
                return true;
            }
            s = (s + 1) & (ID_SLOTS - 1);
        }
        false
    }

    /// Append one obstacle entry with O(1) `(ctx_id, runtime_id)` deduplication.
    /// Returns `PushResult::Full` if `MAX_ENTRIES` is exceeded (never silently drops).
    pub(crate) fn push(&self, entry: GridEntry) -> PushResult {
        let mut s = id_slot(entry.ctx_id, entry.runtime_id);
        for _ in 0..ID_SLOTS {
            let idx = self.id_index.at(s);
            if idx == NONE {
                let n = self.entry_count.load(Relaxed);
                if n >= MAX_ENTRIES {
                    return PushResult::Full;
                }
                self.entries.set_at(n, entry);
                self.id_index.set_at(s, n as u16);
                self.entry_count.store(n + 1, Relaxed);
                return PushResult::Inserted;
            }
            let existing = self.entries.at(usize::from(idx));
            if existing.ctx_id == entry.ctx_id && existing.runtime_id == entry.runtime_id {
                return PushResult::Duplicate;
            }
            s = (s + 1) & (ID_SLOTS - 1);
        }
        PushResult::Full
    }

    /// Number of indexed entries in this pass.
    #[inline]
    pub(crate) fn entry_count(&self) -> usize {
        self.entry_count.load(Acquire)
    }

    /// Number of large obstacles (`>= BIG_RADIUS_M`) indexed in this pass.
    #[inline]
    pub(crate) fn big_count(&self) -> usize {
        self.big_count.load(Acquire)
    }

    /// Number of probes harvested in this pass.
    #[inline]
    pub(crate) fn probe_count(&self) -> usize {
        self.probe_count.load(Acquire)
    }

    /// Sort entries deterministically by `(ctx_id, portable_key)` and build hash buckets, `id_index`, and
    /// big list. Returns `false` if large obstacles exceed `MAX_BIG` (caller counts drop & falls back to X4).
    pub(crate) fn finalize(&self) -> bool {
        let n = self.entry_count.load(Relaxed);
        self.entries.with_mut(|entries| {
            entries[..n].sort_unstable_by(|a, b| {
                a.ctx_id
                    .cmp(&b.ctx_id)
                    .then_with(|| a.portable_key.cmp(&b.portable_key))
                    .then_with(|| a.runtime_id.cmp(&b.runtime_id))
            });
        });

        self.id_index.fill(NONE);
        self.bucket_head.fill(NONE);
        let mut big_n = 0usize;

        // Rebuild `id_index` after sorting so `contains_id` points at finalized indices.
        for idx in 0..n {
            let e = self.entries.at(idx);
            let mut s = id_slot(e.ctx_id, e.runtime_id);
            while self.id_index.at(s) != NONE {
                s = (s + 1) & (ID_SLOTS - 1);
            }
            self.id_index.set_at(s, idx as u16);
        }

        // Push in reverse sorted order so intrusive lists traverse in ascending key order.
        for idx in (0..n).rev() {
            let e = self.entries.at(idx);
            if e.radius >= BIG_RADIUS_M {
                if big_n >= MAX_BIG {
                    return false;
                }
                self.big.set_at(big_n, idx as u16);
                big_n += 1;
            } else {
                let cx = cell_coord(e.world_tf.pos[0]);
                let cy = cell_coord(e.world_tf.pos[1]);
                let cz = cell_coord(e.world_tf.pos[2]);
                let b = cell_bucket(e.ctx_id, cx, cy, cz);
                self.next_in_bucket.set_at(idx, self.bucket_head.at(b));
                self.bucket_head.set_at(b, idx as u16);
            }
        }
        self.big.with_mut(|b| b[..big_n].reverse());
        self.big_count.store(big_n, Release);
        self.entry_count.store(n, Release);
        self.probe_count.store(self.probe_count.load(Relaxed), Release);
        self.sector_count.store(self.sector_count.load(Relaxed), Release);
        true
    }

    /// Query the top `<= TOP_K` highest-threat obstacles for one ship in `ctx_id`, read-only and thread-safe.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn query(
        &self,
        ctx_id: u64,
        self_id: u64,
        ship_tf: &Transform,
        ship_vel: [f32; 4],
        ship_r: f32,
        r_query: f32,
        min_size_tier: i32,
        only_ships: bool,
    ) -> QueryOut {
        let mut top = [Candidate { idx: NONE, clearance: f32::INFINITY, portable_key: u64::MAX }; TOP_K];
        let mut top_len = 0usize;

        let mut consider = |idx: u16| {
            let e = self.entries.at(usize::from(idx));
            if e.ctx_id != ctx_id || e.runtime_id == self_id || e.has_ancestor(self_id) {
                return;
            }
            if only_ships && e.is_ship == 0 {
                return;
            }
            if e.is_ship != 0 && e.size_tier < min_size_tier {
                return;
            }
            let dp = [
                e.world_tf.pos[0] - ship_tf.pos[0],
                e.world_tf.pos[1] - ship_tf.pos[1],
                e.world_tf.pos[2] - ship_tf.pos[2],
                0.0,
            ];
            let max_d = r_query + e.radius;
            if dot3(dp, dp) > max_d * max_d {
                return;
            }
            let clearance = cpa_clearance(ship_tf.pos, ship_vel, ship_r, e.world_tf.pos, e.lin_vel, e.radius);
            let cand = Candidate { idx, clearance, portable_key: e.portable_key };
            if top[..top_len].iter().any(|t| t.idx == idx) {
                return;
            }
            if top_len < TOP_K {
                top[top_len] = cand;
                top_len += 1;
            } else {
                let mut worst = 0usize;
                for i in 1..TOP_K {
                    if top[worst].better_than(&top[i]) {
                        worst = i;
                    }
                }
                if cand.better_than(&top[worst]) {
                    top[worst] = cand;
                }
            }
        };

        // 1. Always check large obstacles (>= 250 m: stations, L/XL capitals, big asteroids).
        let big_n = self.big_count.load(Acquire);
        for i in 0..big_n {
            consider(self.big.at(i));
        }

        // 2. Check the 27 neighboring 2 km cells (deduplicating bucket indices on hash collision).
        let cx0 = cell_coord(ship_tf.pos[0]);
        let cy0 = cell_coord(ship_tf.pos[1]);
        let cz0 = cell_coord(ship_tf.pos[2]);
        let mut seen_buckets = [NONE; 27];
        let mut seen_n = 0usize;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let b = cell_bucket(ctx_id, cx0 + dx, cy0 + dy, cz0 + dz) as u16;
                    if seen_buckets[..seen_n].contains(&b) {
                        continue;
                    }
                    seen_buckets[seen_n] = b;
                    seen_n += 1;
                    let mut cur = self.bucket_head.at(usize::from(b));
                    while cur != NONE {
                        consider(cur);
                        cur = self.next_in_bucket.at(usize::from(cur));
                    }
                }
            }
        }

        let mut min_clearance = f32::INFINITY;
        for c in &top[..top_len] {
            if c.clearance < min_clearance {
                min_clearance = c.clearance;
            }
        }
        // Canonical portable-key order ensures X4 sees identical contact order on every PC.
        top[..top_len].sort_unstable_by(|a, b| a.portable_key.cmp(&b.portable_key));

        let mut contacts = [AvoidanceContact::default(); TOP_K];
        for (dst, cand) in contacts[..top_len].iter_mut().zip(&top[..top_len]) {
            let e = self.entries.at(usize::from(cand.idx));
            *dst = AvoidanceContact {
                id: e.runtime_id,
                is_ship: e.is_ship,
                is_special: e.is_special,
                pad0: [0; 6],
                local_tf: world_to_local(ship_tf, &e.world_tf),
                lin_vel: e.lin_vel,
                ang_vel: e.ang_vel,
                radius: e.radius,
                pad1: [0; 12],
            };
        }
        QueryOut { contacts, count: top_len, min_clearance }
    }
}
