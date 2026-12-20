//! Live multi-player high-attention physics scene bridge (`X4MP_OWN_PHYS_SCENES=1` verify, `=2` active).
//! Partitions active sector scenes across 1..=8 worker shards and guarantees bit-identical contact-impulse ordering.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, lockstep, math, os};

use super::membership::{BodySpec, SceneTable, VerifyReport, verify_membership};
use super::scheduler::{
    ContactPair, IslandRef, MAX_SHARDS, ShardPlan, canonicalize_contact, contacts_digest, partition_scenes,
    sort_contacts, sort_islands,
};

/// Mode value: live physics scene bridge disabled.
pub const MODE_OFF: u32 = 0;
/// Mode value: read-only membership and contact-order verification against X4 scenes.
pub const MODE_VERIFY: u32 = 1;
/// Mode value: rule-based multi-player scene partitioning and parallel canonical contact stepping.
pub const MODE_ACTIVE: u32 = 2;

/// Minimum non-degenerate center-to-center distance for contact normal normalization.
const DIST_EPS: f64 = 1.0e-12;
/// Domain salt for canonical contact-impulse digest hashing (ASCII "physIMP1").
const IMPULSE_DIGEST_SALT: u64 = 0x7068_7973_494d_5031;

/// Cumulative bodies checked by live verify passes.
static STAT_V_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Cumulative bodies or impulses with divergence detected in verify mode.
static STAT_V_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Cumulative canonical re-bodying ops emitted for sector scene changes.
static STAT_REBODY_OPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative canonical contact impulses resolved in active mode.
static STAT_IMPULSES: AtomicU64 = AtomicU64::new(0);
/// Most recent canonical contact-impulse digest.
static STAT_LAST_IMPULSE_DIGEST: AtomicU64 = AtomicU64::new(0);
/// Most recent physics scene step duration in microseconds.
static STAT_STEP_US: AtomicU64 = AtomicU64::new(0);

/// High-attention player view-point anchor ingested before scene partitioning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerAnchor {
    /// Client slot ordinal (ignored during scene ordering so all players are symmetric).
    pub player_slot: u32,
    /// Portable runtime ID of the anchor ship/zone.
    pub anchor_rid: u64,
    /// Sector identifier requiring an active high-attention physics scene.
    pub sector_id: u32,
    /// High-attention bubble radius in meters.
    pub attention_radius: f32,
    /// World-space anchor coordinates `[x, y, z]`.
    pub pos: [f64; 3],
}

impl PlayerAnchor {
    /// Empty placeholder anchor for fixed-array initialization.
    pub const EMPTY: Self =
        Self { player_slot: 0, anchor_rid: 0, sector_id: 0, attention_radius: 0.0, pos: [0.0; 3] };
}

/// Live rigid-body snapshot ingested from X4 `Destructible`/`JoltBody` before scene assignment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveBodyFrame {
    /// Portable owner runtime ID (`Component::RUNTIME_ID`, `+0x8`).
    pub owner_rid: u64,
    /// Authoritative logical sector containing this body.
    pub sector_id: u32,
    /// Sector of the Jolt `PhysicsScene` X4 currently holds this body in (checked in verify mode).
    pub observed_scene_sector: u32,
    /// Parent entity runtime ID (`0` if free-flying).
    pub parent_rid: u64,
    /// Physics layer / motion flags.
    pub flags: u32,
    /// World-space body position `[x, y, z]`.
    pub pos: [f64; 3],
    /// World-space linear velocity `[vx, vy, vz]`.
    pub vel: [f32; 3],
    /// Collision sphere radius in meters.
    pub radius: f32,
    /// Inverse mass (`0.0` for static or kinematic bodies).
    pub inv_mass: f32,
    /// Coefficient of restitution in `[0.0, 1.0]`.
    pub restitution: f32,
}

impl LiveBodyFrame {
    /// Empty placeholder body frame for fixed-array initialization.
    pub const EMPTY: Self = Self {
        owner_rid: 0,
        sector_id: 0,
        observed_scene_sector: 0,
        parent_rid: 0,
        flags: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        radius: 0.0,
        inv_mass: 0.0,
        restitution: 0.0,
    };

    /// Canonical sort key `(sector_id, owner_rid, parent_rid)`.
    #[inline]
    const fn sort_key(&self) -> (u32, u64, u64) {
        (self.sector_id, self.owner_rid, self.parent_rid)
    }
}

/// Canonical re-bodying command emitted when an owner must move into its rule-assigned sector scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebodyOp {
    /// Portable owner runtime ID to destroy/re-create (`Destructible` slots 905 / 904).
    pub owner_rid: u64,
    /// Previous Jolt scene sector reported by X4 (`0` if unbodied).
    pub from_sector: u32,
    /// Target active sector scene assigned by the rule table.
    pub to_sector: u32,
    /// Deterministic `BodyId` allocated by `SceneTable`.
    pub body_id: u32,
}

impl RebodyOp {
    /// Empty placeholder re-body op for fixed-array initialization.
    pub const EMPTY: Self = Self { owner_rid: 0, from_sector: 0, to_sector: 0, body_id: 0 };
}

/// Canonical resolved normal contact impulse emitted in strict sorted order by `commit_canonical_contacts`.
#[derive(Clone, Copy, Debug)]
pub struct ContactImpulse {
    /// Sector physics scene containing this contact.
    pub sector_id: u32,
    /// First body runtime ID (always `body_a_rid <= body_b_rid`).
    pub body_a_rid: u64,
    /// Second body runtime ID.
    pub body_b_rid: u64,
    /// Sub-shape index within the compound hull.
    pub sub_shape_id: u32,
    /// Unit contact normal from `body_a` toward `body_b`.
    pub normal: [f32; 3],
    /// Penetration depth in meters.
    pub penetration: f32,
    /// Scalar normal impulse magnitude (`>= 0.0`).
    pub impulse_mag: f32,
    /// Velocity delta applied to `body_a`.
    pub delta_vel_a: [f32; 3],
    /// Velocity delta applied to `body_b`.
    pub delta_vel_b: [f32; 3],
}

impl ContactImpulse {
    /// Empty placeholder impulse for fixed-array output initialization.
    pub const EMPTY: Self = Self {
        sector_id: 0,
        body_a_rid: 0,
        body_b_rid: 0,
        sub_shape_id: 0,
        normal: [0.0; 3],
        penetration: 0.0,
        impulse_mag: 0.0,
        delta_vel_a: [0.0; 3],
        delta_vel_b: [0.0; 3],
    };
}

impl PartialEq for ContactImpulse {
    /// Exact bit-level equality across all integer and IEEE-754 float lanes.
    fn eq(&self, other: &Self) -> bool {
        self.sector_id == other.sector_id
            && self.body_a_rid == other.body_a_rid
            && self.body_b_rid == other.body_b_rid
            && self.sub_shape_id == other.sub_shape_id
            && self.normal[0].to_bits() == other.normal[0].to_bits()
            && self.normal[1].to_bits() == other.normal[1].to_bits()
            && self.normal[2].to_bits() == other.normal[2].to_bits()
            && self.penetration.to_bits() == other.penetration.to_bits()
            && self.impulse_mag.to_bits() == other.impulse_mag.to_bits()
            && self.delta_vel_a[0].to_bits() == other.delta_vel_a[0].to_bits()
            && self.delta_vel_a[1].to_bits() == other.delta_vel_a[1].to_bits()
            && self.delta_vel_a[2].to_bits() == other.delta_vel_a[2].to_bits()
            && self.delta_vel_b[0].to_bits() == other.delta_vel_b[0].to_bits()
            && self.delta_vel_b[1].to_bits() == other.delta_vel_b[1].to_bits()
            && self.delta_vel_b[2].to_bits() == other.delta_vel_b[2].to_bits()
    }
}

impl Eq for ContactImpulse {}

/// Summary returned by `commit_canonical_contacts` for one physics scene pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneStepSummary {
    /// Mode executed (`MODE_OFF`, `MODE_VERIFY`, or `MODE_ACTIVE`).
    pub mode: u32,
    /// Number of active high-attention sector scenes.
    pub active_scenes: usize,
    /// Bodies admitted or re-parented this pass.
    pub admitted_bodies: usize,
    /// Re-body operations required to align X4 scenes with the rule table.
    pub rebody_count: usize,
    /// Bodies checked by membership verification.
    pub verify_checked: u64,
    /// Wrong-scene bodies detected by membership verification.
    pub verify_bad_scene: u64,
    /// Canonical contacts collected and sorted across all shards.
    pub contacts_found: usize,
    /// Canonical contact impulses resolved and written to output.
    pub impulses_committed: usize,
    /// Number of canonical contact islands scheduled.
    pub islands_count: usize,
    /// Combined canonical scene membership digest.
    pub scene_digest: u64,
    /// Canonical sorted contacts digest.
    pub contact_digest: u64,
    /// Canonical resolved impulses digest.
    pub impulse_digest: u64,
    /// Elapsed pass time in microseconds.
    pub step_us: u64,
}

/// Placeholder contact pair for fixed-array shard buffer initialization.
const EMPTY_CONTACT: ContactPair = ContactPair {
    sector_id: 0,
    body_a_rid: 0,
    body_b_rid: 0,
    sub_shape_id: 0,
    penetration: 0.0,
    normal: [0.0; 3],
};

/// Placeholder island reference for fixed-array initialization.
const EMPTY_ISLAND: IslandRef =
    IslandRef { sector_id: 0, min_body_rid: 0, body_count: 0, first_contact: 0, contact_count: 0 };

/// Normalize `-0.0` to `+0.0` so velocity deltas are bit-identical across sign flips.
#[inline]
fn clean_f32(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

/// Sift root down in a `LiveBodyFrame` max-heap keyed by `(sector_id, owner_rid, parent_rid)`.
fn sift_down_live_bodies(slice: &mut [LiveBodyFrame], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].sort_key() > slice[largest].sort_key() {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].sort_key() > slice[largest].sort_key() {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `bodies` in place by `(sector_id, owner_rid, parent_rid)` via iterative heap sort.
fn sort_live_bodies(bodies: &mut [LiveBodyFrame]) {
    let len = bodies.len();
    if len < 2 {
        return;
    }
    for start in (0..len / 2).rev() {
        sift_down_live_bodies(bodies, start, len);
    }
    for end in (1..len).rev() {
        bodies.swap(0, end);
        sift_down_live_bodies(bodies, 0, end);
    }
}

/// Compute a 64-bit bit-exact digest over a canonical slice of `ContactImpulse` records.
pub fn impulses_digest(impulses: &[ContactImpulse]) -> u64 {
    let mut h = lockstep::mix(IMPULSE_DIGEST_SALT ^ (impulses.len() as u64));
    for imp in impulses {
        h = lockstep::mix(h ^ u64::from(imp.sector_id));
        h = lockstep::mix(h ^ imp.body_a_rid);
        h = lockstep::mix(h ^ imp.body_b_rid);
        h = lockstep::mix(h ^ ((u64::from(imp.sub_shape_id) << 32) | u64::from(imp.impulse_mag.to_bits())));
        h = lockstep::mix(
            h ^ ((u64::from(imp.delta_vel_a[0].to_bits()) << 32) | u64::from(imp.delta_vel_a[1].to_bits())),
        );
        h = lockstep::mix(
            h ^ ((u64::from(imp.delta_vel_a[2].to_bits()) << 32) | u64::from(imp.delta_vel_b[0].to_bits())),
        );
        h = lockstep::mix(
            h ^ ((u64::from(imp.delta_vel_b[1].to_bits()) << 32) | u64::from(imp.delta_vel_b[2].to_bits())),
        );
    }
    h
}

/// Compare two `ContactImpulse` slices bit-for-bit; returns `(checked, diffs)` and updates verify counters.
pub fn verify_contact_impulses(expected: &[ContactImpulse], observed: &[ContactImpulse]) -> (u64, u64) {
    let max_len = expected.len().max(observed.len());
    let mut diffs = 0u64;
    for i in 0..max_len {
        match (expected.get(i), observed.get(i)) {
            (Some(a), Some(b)) if a == b => {}
            _ => diffs += 1,
        }
    }
    let checked = max_len as u64;
    STAT_V_CHECKED.fetch_add(checked, Relaxed);
    STAT_V_DIFFS.fetch_add(diffs, Relaxed);
    (checked, diffs)
}

/// Detect sphere-vs-sphere overlap between two bodies in the same sector, returning a canonical `ContactPair`.
fn detect_pair_contact(a: &LiveBodyFrame, b: &LiveBodyFrame) -> Option<ContactPair> {
    let r_sum = f64::from(a.radius) + f64::from(b.radius);
    if r_sum <= 0.0 || !r_sum.is_finite() {
        return None;
    }
    let dx = b.pos[0] - a.pos[0];
    let dy = b.pos[1] - a.pos[1];
    let dz = b.pos[2] - a.pos[2];
    let dist_sq = (dx * dx + dy * dy) + dz * dz;
    if dist_sq >= r_sum * r_sum {
        return None;
    }
    let (normal, penetration) = if dist_sq > DIST_EPS {
        let dist = math::sqrt(dist_sq);
        let inv = 1.0 / dist;
        ([(dx * inv) as f32, (dy * inv) as f32, (dz * inv) as f32], (r_sum - dist) as f32)
    } else {
        ([1.0_f32, 0.0, 0.0], r_sum as f32)
    };
    Some(canonicalize_contact(ContactPair {
        sector_id: a.sector_id,
        body_a_rid: a.owner_rid,
        body_b_rid: b.owner_rid,
        sub_shape_id: 0,
        penetration,
        normal,
    }))
}

/// Safe `no_std` live bridge orchestrating multi-player scene partitioning, parallel shard stepping, and canonical impulses.
pub struct LivePhysicsBridge<const MAX_SCENES: usize, const MAX_BODIES: usize, const MAX_CONTACTS: usize> {
    /// Active mode (`MODE_OFF`, `MODE_VERIFY`, or `MODE_ACTIVE`).
    mode: u32,
    /// Rule-based scene ownership and deterministic `BodyId` table.
    pub table: SceneTable<MAX_SCENES, MAX_BODIES>,
    /// Canonical sorted rigid-body snapshots for the current pass.
    bodies: [LiveBodyFrame; MAX_BODIES],
    /// Number of valid staged bodies in `bodies`.
    body_len: usize,
    /// Re-body operations emitted by `assign_bodies_to_scenes`.
    rebody_ops: [RebodyOp; MAX_BODIES],
    /// Number of valid entries in `rebody_ops`.
    rebody_len: usize,
    /// Last admitted body count from `assign_bodies_to_scenes`.
    last_admitted: usize,
    /// Last membership verification report from `assign_bodies_to_scenes`.
    last_verify: VerifyReport,
    /// Disjoint per-worker-shard contact buffers filled during `step_scenes_parallel`.
    shard_contacts: [[ContactPair; MAX_CONTACTS]; MAX_SHARDS],
    /// Number of contacts written into each shard buffer.
    shard_contact_len: [usize; MAX_SHARDS],
    /// Optional raw contacts ingested from X4 Jolt callbacks before canonical commit.
    external_contacts: [ContactPair; MAX_CONTACTS],
    /// Number of externally ingested contacts.
    external_contact_len: usize,
    /// Merged and canonically sorted contacts produced by `commit_canonical_contacts`.
    merged_contacts: [ContactPair; MAX_CONTACTS],
    /// Number of valid entries in `merged_contacts`.
    merged_contact_len: usize,
    /// Canonical contact islands built during `commit_canonical_contacts`.
    islands: [IslandRef; MAX_CONTACTS],
    /// Number of valid entries in `islands`.
    island_len: usize,
    /// Latest deterministic shard plan from `step_scenes_parallel`.
    last_plan: ShardPlan<MAX_SCENES>,
    /// Timestamp captured at the start of `step_scenes_parallel`.
    step_start_ns: u64,
}

impl<const MAX_SCENES: usize, const MAX_BODIES: usize, const MAX_CONTACTS: usize>
    LivePhysicsBridge<MAX_SCENES, MAX_BODIES, MAX_CONTACTS>
{
    /// Create a new live physics scene bridge initialized to `mode` (`0` off, `1` verify, `2` active).
    pub const fn new_with_mode(mode: u32) -> Self {
        Self {
            mode,
            table: SceneTable::new(),
            bodies: [LiveBodyFrame::EMPTY; MAX_BODIES],
            body_len: 0,
            rebody_ops: [RebodyOp::EMPTY; MAX_BODIES],
            rebody_len: 0,
            last_admitted: 0,
            last_verify: VerifyReport { checked_bodies: 0, bad_scene: 0, active_scenes: 0, digest: 0 },
            shard_contacts: [[EMPTY_CONTACT; MAX_CONTACTS]; MAX_SHARDS],
            shard_contact_len: [0; MAX_SHARDS],
            external_contacts: [EMPTY_CONTACT; MAX_CONTACTS],
            external_contact_len: 0,
            merged_contacts: [EMPTY_CONTACT; MAX_CONTACTS],
            merged_contact_len: 0,
            islands: [EMPTY_ISLAND; MAX_CONTACTS],
            island_len: 0,
            last_plan: ShardPlan {
                shards: [super::scheduler::SceneBatch::new(); MAX_SHARDS],
                shard_count: 1,
            },
            step_start_ns: 0,
        }
    }

    /// Create a new live physics scene bridge reading `X4MP_OWN_PHYS_SCENES` via `super::mode()`.
    pub fn new() -> Self {
        Self::new_with_mode(super::mode())
    }

    /// Return the configured mode (`0` off, `1` verify, `2` active).
    #[inline]
    pub const fn mode(&self) -> u32 {
        self.mode
    }

    /// Override the configured mode (`0..=2`).
    #[inline]
    pub fn set_mode(&mut self, mode: u32) {
        self.mode = mode.min(MODE_ACTIVE);
    }

    /// Recompute active high-attention sector scenes from all player anchors (order- and slot-independent).
    pub fn ingest_player_anchors(&mut self, anchors: &[PlayerAnchor]) -> usize {
        let mut sectors = [0u32; MAX_SCENES];
        let mut count = 0usize;
        for a in anchors {
            if a.sector_id != 0 && count < MAX_SCENES {
                sectors[count] = a.sector_id;
                count += 1;
            }
        }
        self.table.compute_active_scenes(&sectors[..count])
    }

    /// Assign `bodies` into active scenes deterministically, verify X4 placements, and emit canonical re-body ops.
    pub fn assign_bodies_to_scenes(&mut self, bodies: &[LiveBodyFrame]) -> (usize, VerifyReport) {
        let count = bodies.len().min(MAX_BODIES);
        self.bodies[..count].copy_from_slice(&bodies[..count]);
        sort_live_bodies(&mut self.bodies[..count]);
        self.body_len = count;

        let mut specs = [BodySpec { owner_rid: 0, sector_id: 0, parent_rid: 0, flags: 0 }; MAX_BODIES];
        let mut observed = [(0u64, 0u32); MAX_BODIES];
        for i in 0..count {
            let b = self.bodies[i];
            specs[i] = BodySpec {
                owner_rid: b.owner_rid,
                sector_id: b.sector_id,
                parent_rid: b.parent_rid,
                flags: b.flags,
            };
            observed[i] = (b.owner_rid, b.observed_scene_sector);
        }

        let admitted = self.table.admit_bodies(&mut specs[..count]);
        let report = verify_membership(&self.table, &observed[..count]);
        self.last_admitted = admitted;
        self.last_verify = report;

        // Emit canonical portable-key re-body ops for admitted bodies whose observed X4 scene disagrees.
        let mut rebody_n = 0usize;
        for i in 0..count {
            let b = self.bodies[i];
            if let Some(sb) = self.table.body_of(b.owner_rid)
                && b.observed_scene_sector != sb.sector_id
                && rebody_n < MAX_BODIES
            {
                self.rebody_ops[rebody_n] = RebodyOp {
                    owner_rid: b.owner_rid,
                    from_sector: b.observed_scene_sector,
                    to_sector: sb.sector_id,
                    body_id: sb.body_id,
                };
                rebody_n += 1;
            }
        }
        self.rebody_len = rebody_n;
        (admitted, report)
    }

    /// Stage optional raw contacts observed from X4 Jolt callbacks for canonical commit alongside narrowphase contacts.
    pub fn ingest_external_contacts(&mut self, contacts: &[ContactPair]) -> usize {
        let count = contacts.len().min(MAX_CONTACTS);
        for (i, contact) in contacts.iter().copied().enumerate().take(count) {
            self.external_contacts[i] = canonicalize_contact(contact);
        }
        self.external_contact_len = count;
        count
    }

    /// Partition active scenes across `worker_count` shards (`1..=8`) and execute narrowphase contact discovery per shard.
    pub fn step_scenes_parallel(&mut self, worker_count: usize) -> ShardPlan<MAX_SCENES> {
        self.step_scenes_parallel_ordered(worker_count, false)
    }

    /// Partition active scenes across `worker_count` shards with optional reversed shard execution order.
    pub fn step_scenes_parallel_ordered(
        &mut self,
        worker_count: usize,
        reverse_shards: bool,
    ) -> ShardPlan<MAX_SCENES> {
        self.step_start_ns = os::now_ns();
        for len in &mut self.shard_contact_len {
            *len = 0;
        }
        let plan = partition_scenes::<MAX_SCENES>(self.table.active_scenes(), worker_count);
        self.last_plan = plan;
        if self.mode == MODE_OFF {
            return plan;
        }

        let shard_count = plan.shard_count;
        for s in 0..shard_count {
            let shard_idx = if reverse_shards { shard_count - 1 - s } else { s };
            let sectors = plan.shards[shard_idx].sector_ids();
            let mut written = 0usize;
            for &sec in sectors {
                let Some(start) = self.bodies[..self.body_len].iter().position(|b| b.sector_id == sec) else {
                    continue;
                };
                let mut end = start;
                while end < self.body_len && self.bodies[end].sector_id == sec {
                    end += 1;
                }
                for i in start..end {
                    for j in (i + 1)..end {
                        if let Some(pair) = detect_pair_contact(&self.bodies[i], &self.bodies[j])
                            && written < MAX_CONTACTS
                        {
                            self.shard_contacts[shard_idx][written] = pair;
                            written += 1;
                        }
                    }
                }
            }
            self.shard_contact_len[shard_idx] = written;
        }
        plan
    }

    /// Look up the index of `owner_rid` inside `self.bodies[..self.body_len]` for `sector_id`.
    #[inline]
    fn find_body_idx(&self, sector_id: u32, owner_rid: u64) -> Option<usize> {
        self.bodies[..self.body_len]
            .binary_search_by_key(&(sector_id, owner_rid), |b| (b.sector_id, b.owner_rid))
            .ok()
    }

    /// Build canonical sorted `IslandRef` groups over `self.merged_contacts[..total]`.
    fn build_canonical_islands(&mut self, total: usize) -> usize {
        let mut count = 0usize;
        let mut i = 0usize;
        while i < total && count < MAX_CONTACTS {
            let sec = self.merged_contacts[i].sector_id;
            let mut min_rid = self.merged_contacts[i].body_a_rid;
            let first = i;
            let mut end = i + 1;
            while end < total && self.merged_contacts[end].sector_id == sec {
                if self.merged_contacts[end].body_a_rid < min_rid {
                    min_rid = self.merged_contacts[end].body_a_rid;
                }
                end += 1;
            }
            self.islands[count] = IslandRef {
                sector_id: sec,
                min_body_rid: min_rid,
                body_count: ((end - first) * 2) as u32,
                first_contact: first as u32,
                contact_count: (end - first) as u32,
            };
            count += 1;
            i = end;
        }
        sort_islands(&mut self.islands[..count]);
        self.island_len = count;
        count
    }

    /// Merge shard contacts, sort canonically, resolve impulses in active mode, and update telemetry.
    pub fn commit_canonical_contacts(&mut self, impulses_out: &mut [ContactImpulse]) -> SceneStepSummary {
        let mode = self.mode;
        if mode == MODE_OFF {
            return SceneStepSummary { mode, ..SceneStepSummary::default() };
        }

        let mut total = 0usize;
        for s in 0..self.last_plan.shard_count {
            let n = self.shard_contact_len[s];
            for k in 0..n {
                if total < MAX_CONTACTS {
                    self.merged_contacts[total] = self.shard_contacts[s][k];
                    total += 1;
                }
            }
        }
        for k in 0..self.external_contact_len {
            if total < MAX_CONTACTS {
                self.merged_contacts[total] = self.external_contacts[k];
                total += 1;
            }
        }

        sort_contacts(&mut self.merged_contacts[..total]);
        self.merged_contact_len = total;
        let islands_count = self.build_canonical_islands(total);
        let c_digest = contacts_digest(&self.merged_contacts[..total]);

        let mut committed = 0usize;
        if mode == MODE_ACTIVE {
            let out_cap = impulses_out.len();
            for k in 0..total {
                let c = self.merged_contacts[k];
                let (Some(ia), Some(ib)) = (
                    self.find_body_idx(c.sector_id, c.body_a_rid),
                    self.find_body_idx(c.sector_id, c.body_b_rid),
                ) else {
                    continue;
                };
                let ba = self.bodies[ia];
                let bb = self.bodies[ib];
                let inv_mass_sum = ba.inv_mass + bb.inv_mass;
                let rvx = bb.vel[0] - ba.vel[0];
                let rvy = bb.vel[1] - ba.vel[1];
                let rvz = bb.vel[2] - ba.vel[2];
                let v_rel_n = (rvx * c.normal[0] + rvy * c.normal[1]) + rvz * c.normal[2];

                let (j, dva, dvb) = if v_rel_n < 0.0 && inv_mass_sum > 0.0 {
                    let e = ba.restitution.min(bb.restitution).clamp(0.0, 1.0);
                    let j_mag = (-(1.0 + e) * v_rel_n) / inv_mass_sum;
                    let scale_a = j_mag * ba.inv_mass;
                    let scale_b = j_mag * bb.inv_mass;
                    let dva = [
                        clean_f32(-(c.normal[0] * scale_a)),
                        clean_f32(-(c.normal[1] * scale_a)),
                        clean_f32(-(c.normal[2] * scale_a)),
                    ];
                    let dvb = [
                        clean_f32(c.normal[0] * scale_b),
                        clean_f32(c.normal[1] * scale_b),
                        clean_f32(c.normal[2] * scale_b),
                    ];
                    for axis in 0..3 {
                        self.bodies[ia].vel[axis] = clean_f32(self.bodies[ia].vel[axis] + dva[axis]);
                        self.bodies[ib].vel[axis] = clean_f32(self.bodies[ib].vel[axis] + dvb[axis]);
                    }
                    (j_mag, dva, dvb)
                } else {
                    (0.0, [0.0; 3], [0.0; 3])
                };

                if committed < out_cap {
                    impulses_out[committed] = ContactImpulse {
                        sector_id: c.sector_id,
                        body_a_rid: c.body_a_rid,
                        body_b_rid: c.body_b_rid,
                        sub_shape_id: c.sub_shape_id,
                        normal: c.normal,
                        penetration: c.penetration,
                        impulse_mag: j,
                        delta_vel_a: dva,
                        delta_vel_b: dvb,
                    };
                    committed += 1;
                }
            }
        }

        let imp_digest = impulses_digest(&impulses_out[..committed]);
        let s_digest = self.table.total_digest();
        let active_scenes = self.table.active_scenes().len();
        let elapsed_us =
            if self.step_start_ns != 0 { os::now_ns().saturating_sub(self.step_start_ns) / 1000 } else { 0 };

        super::record_step(
            active_scenes as u64,
            self.last_admitted as u64,
            self.last_verify.bad_scene,
            total as u64,
            s_digest,
        );
        STAT_V_CHECKED.fetch_add(self.last_verify.checked_bodies, Relaxed);
        if mode == MODE_VERIFY {
            STAT_V_DIFFS.fetch_add(self.last_verify.bad_scene, Relaxed);
        } else if mode == MODE_ACTIVE {
            STAT_REBODY_OPS.fetch_add(self.rebody_len as u64, Relaxed);
            STAT_IMPULSES.fetch_add(committed as u64, Relaxed);
            STAT_LAST_IMPULSE_DIGEST.store(imp_digest, Relaxed);
        }
        STAT_STEP_US.store(elapsed_us, Relaxed);

        SceneStepSummary {
            mode,
            active_scenes,
            admitted_bodies: self.last_admitted,
            rebody_count: self.rebody_len,
            verify_checked: self.last_verify.checked_bodies,
            verify_bad_scene: self.last_verify.bad_scene,
            contacts_found: total,
            impulses_committed: committed,
            islands_count,
            scene_digest: s_digest,
            contact_digest: c_digest,
            impulse_digest: imp_digest,
            step_us: elapsed_us,
        }
    }

    /// Borrow canonical re-body ops emitted by the latest `assign_bodies_to_scenes`.
    pub fn rebody_ops(&self) -> &[RebodyOp] {
        &self.rebody_ops[..self.rebody_len]
    }

    /// Borrow canonical sorted contacts produced by the latest `commit_canonical_contacts`.
    pub fn canonical_contacts(&self) -> &[ContactPair] {
        &self.merged_contacts[..self.merged_contact_len]
    }

    /// Borrow canonical sorted islands produced by the latest `commit_canonical_contacts`.
    pub fn canonical_islands(&self) -> &[IslandRef] {
        &self.islands[..self.island_len]
    }

    /// Borrow the current post-impulse staged bodies in canonical `(sector_id, owner_rid)` order.
    pub fn bodies(&self) -> &[LiveBodyFrame] {
        &self.bodies[..self.body_len]
    }
}

impl<const MAX_SCENES: usize, const MAX_BODIES: usize, const MAX_CONTACTS: usize> Default
    for LivePhysicsBridge<MAX_SCENES, MAX_BODIES, MAX_CONTACTS>
{
    /// Default bridge reading `X4MP_OWN_PHYS_SCENES`.
    fn default() -> Self {
        Self::new()
    }
}

/// Emit live physics scene bridge telemetry fields into `row`.
pub fn fields(row: &mut Row<'_>) {
    row.u64("physc_v_checked", STAT_V_CHECKED.load(Relaxed));
    row.u64("physc_v_diffs", STAT_V_DIFFS.load(Relaxed));
    row.u64("physc_rebody", STAT_REBODY_OPS.load(Relaxed));
    row.u64("physc_impulses", STAT_IMPULSES.load(Relaxed));
    row.hex64("physc_impulse_digest", STAT_LAST_IMPULSE_DIGEST.load(Relaxed));
    row.u64("physc_step_us", STAT_STEP_US.load(Relaxed));
}
