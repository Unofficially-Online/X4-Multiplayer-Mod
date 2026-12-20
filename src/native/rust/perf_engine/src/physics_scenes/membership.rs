//! Rule-based multi-player physics scene ownership (`SceneTable`) and membership verification.
//! Active scenes are computed purely from the sorted union of all player view-point sectors, never biased to player 1.
use x4::lockstep;

/// Pending body admission or re-parenting descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySpec {
    /// Runtime entity identifier owning the rigid body.
    pub owner_rid: u64,
    /// Target sector identifier for this body's physics scene.
    pub sector_id: u32,
    /// Parent entity runtime ID (e.g., station dock or carrier; 0 if free-flying).
    pub parent_rid: u64,
    /// Physics layer / motion flags.
    pub flags: u32,
}

impl BodySpec {
    /// Canonical admission sort key `(sector_id, owner_rid, parent_rid)`.
    pub const fn sort_key(&self) -> (u32, u64, u64) {
        (self.sector_id, self.owner_rid, self.parent_rid)
    }
}

/// Admitted rigid body assigned a deterministic per-scene `body_id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneBody {
    /// Runtime entity identifier owning the body.
    pub owner_rid: u64,
    /// Deterministic monotonic body identifier within `sector_id`.
    pub body_id: u32,
    /// Active sector physics scene hosting this body.
    pub sector_id: u32,
    /// Parent runtime ID at admission (re-parenting triggers canonical re-admission).
    pub parent_rid: u64,
}

impl SceneBody {
    /// Placeholder empty body for fixed-array initialization.
    pub const EMPTY: Self = Self { owner_rid: 0, body_id: 0, sector_id: 0, parent_rid: 0 };

    /// Canonical table sort key `(sector_id, body_id, owner_rid)`.
    pub const fn sort_key(&self) -> (u32, u32, u64) {
        (self.sector_id, self.body_id, self.owner_rid)
    }
}

/// One active per-sector physics scene record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneEntry {
    /// Sector identifier owning this physics scene.
    pub sector_id: u32,
    /// Next deterministic `body_id` allocated on admission in this scene.
    pub next_body_id: u32,
    /// Number of bodies currently residing in this scene.
    pub body_count: u32,
    /// Canonical 64-bit membership digest for this scene.
    pub digest: u64,
}

impl SceneEntry {
    /// Placeholder empty scene for fixed-array initialization.
    pub const EMPTY: Self = Self { sector_id: 0, next_body_id: 1, body_count: 0, digest: 0 };
}

/// Summary returned by `verify_membership` comparing live observed scene placements against `SceneTable`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    /// Total observed bodies checked.
    pub checked_bodies: u64,
    /// Observed bodies in the wrong or inactive physics scene.
    pub bad_scene: u64,
    /// Number of active scenes in the authoritative table.
    pub active_scenes: u32,
    /// Combined canonical membership digest across all active scenes.
    pub digest: u64,
}

/// Sift root down in a `u32` max-heap over `slice[..end]`.
fn sift_down_u32(slice: &mut [u32], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left] > slice[largest] {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right] > slice[largest] {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `values` in ascending order using in-place iterative heap sort.
fn sort_u32(values: &mut [u32]) {
    let len = values.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_u32(values, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        values.swap(0, end);
        sift_down_u32(values, 0, end);
    }
}

/// Sift root down in a `BodySpec` max-heap keyed by `sort_key()`.
fn sift_down_specs(slice: &mut [BodySpec], mut root: usize, end: usize) {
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

/// Sort `specs` in place by `(sector_id, owner_rid, parent_rid)` via iterative heap sort.
pub fn sort_body_specs(specs: &mut [BodySpec]) {
    let len = specs.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_specs(specs, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        specs.swap(0, end);
        sift_down_specs(specs, 0, end);
    }
}

/// Sift root down in a `SceneBody` max-heap keyed by `sort_key()`.
fn sift_down_bodies(slice: &mut [SceneBody], mut root: usize, end: usize) {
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

/// Sort `bodies` in place by `(sector_id, body_id, owner_rid)` via iterative heap sort.
fn sort_scene_bodies(bodies: &mut [SceneBody]) {
    let len = bodies.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_bodies(bodies, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        bodies.swap(0, end);
        sift_down_bodies(bodies, 0, end);
    }
}

/// Compute a canonical 64-bit membership digest for `sector_id` over sorted `bodies`.
pub fn compute_scene_digest(sector_id: u32, bodies: &[SceneBody]) -> u64 {
    let mut count = 0u64;
    let mut h = lockstep::mix(u64::from(sector_id) ^ 0x7068_7973_5343_4e31);
    for b in bodies {
        if b.sector_id == sector_id {
            count += 1;
            h = lockstep::mix(h ^ b.owner_rid);
            h = lockstep::mix(h ^ (u64::from(b.body_id) << 32 | (b.parent_rid & u32::MAX as u64)));
            h = lockstep::mix(h ^ (b.parent_rid >> 32));
        }
    }
    lockstep::mix(h ^ count)
}

/// Fixed-capacity rule-based multi-player physics scene ownership table (`no_std`, zero allocation).
#[derive(Clone, Copy, Debug)]
pub struct SceneTable<const MAX_SCENES: usize, const MAX_BODIES: usize> {
    /// Active physics scenes kept in ascending `sector_id` order.
    scenes: [SceneEntry; MAX_SCENES],
    /// Number of active scenes.
    scene_len: usize,
    /// Admitted bodies kept in ascending `(sector_id, body_id, owner_rid)` order.
    bodies: [SceneBody; MAX_BODIES],
    /// Number of admitted bodies.
    body_len: usize,
}

impl<const MAX_SCENES: usize, const MAX_BODIES: usize> SceneTable<MAX_SCENES, MAX_BODIES> {
    /// Create an empty physics scene ownership table.
    pub const fn new() -> Self {
        Self {
            scenes: [SceneEntry::EMPTY; MAX_SCENES],
            scene_len: 0,
            bodies: [SceneBody::EMPTY; MAX_BODIES],
            body_len: 0,
        }
    }

    /// Recompute active physics scenes as the sorted deduplicated union of all non-zero player view-point sectors.
    pub fn compute_active_scenes(&mut self, player_sectors: &[u32]) -> usize {
        let mut sorted = [0u32; MAX_SCENES];
        let mut raw_len = 0usize;
        for &sec in player_sectors {
            if sec == 0 {
                continue;
            }
            if raw_len < MAX_SCENES {
                sorted[raw_len] = sec;
                raw_len += 1;
            }
        }
        sort_u32(&mut sorted[..raw_len]);
        let mut next_scenes = [SceneEntry::EMPTY; MAX_SCENES];
        let mut next_len = 0usize;
        for &sec in &sorted[..raw_len] {
            if next_len > 0 && next_scenes[next_len - 1].sector_id == sec {
                continue;
            }
            // Preserve monotonic body_id counter for sectors that remain active across ticks.
            let prev_next_id = self.scenes[..self.scene_len]
                .binary_search_by_key(&sec, |s| s.sector_id)
                .map_or(1, |idx| self.scenes[idx].next_body_id);
            next_scenes[next_len] =
                SceneEntry { sector_id: sec, next_body_id: prev_next_id, body_count: 0, digest: 0 };
            next_len += 1;
        }
        self.scenes = next_scenes;
        self.scene_len = next_len;
        // Evict bodies whose sector is no longer active.
        let mut kept = 0usize;
        for i in 0..self.body_len {
            let b = self.bodies[i];
            if self.scene_index(b.sector_id).is_some() {
                self.bodies[kept] = b;
                kept += 1;
            }
        }
        self.body_len = kept;
        self.refresh_scene_digests();
        self.scene_len
    }

    /// Look up the index of active `sector_id` in `self.scenes`.
    pub fn scene_index(&self, sector_id: u32) -> Option<usize> {
        self.scenes[..self.scene_len].binary_search_by_key(&sector_id, |s| s.sector_id).ok()
    }

    /// Admit or re-parent `pending` bodies deterministically in sorted `(sector_id, owner_rid, parent_rid)` order.
    pub fn admit_bodies(&mut self, pending: &mut [BodySpec]) -> usize {
        sort_body_specs(pending);
        let mut admitted = 0usize;
        for spec in pending.iter() {
            let Some(scene_idx) = self.scene_index(spec.sector_id) else {
                continue;
            };
            if let Some(pos) = self.bodies[..self.body_len].iter().position(|b| b.owner_rid == spec.owner_rid)
            {
                let cur = self.bodies[pos];
                if cur.sector_id == spec.sector_id && cur.parent_rid == spec.parent_rid {
                    continue;
                }
                let body_id = self.scenes[scene_idx].next_body_id;
                self.scenes[scene_idx].next_body_id = body_id.wrapping_add(1).max(1);
                self.bodies[pos] = SceneBody {
                    owner_rid: spec.owner_rid,
                    body_id,
                    sector_id: spec.sector_id,
                    parent_rid: spec.parent_rid,
                };
                admitted += 1;
                continue;
            }
            if self.body_len >= MAX_BODIES {
                continue;
            }
            let body_id = self.scenes[scene_idx].next_body_id;
            self.scenes[scene_idx].next_body_id = body_id.wrapping_add(1).max(1);
            self.bodies[self.body_len] = SceneBody {
                owner_rid: spec.owner_rid,
                body_id,
                sector_id: spec.sector_id,
                parent_rid: spec.parent_rid,
            };
            self.body_len += 1;
            admitted += 1;
        }
        sort_scene_bodies(&mut self.bodies[..self.body_len]);
        self.refresh_scene_digests();
        admitted
    }

    /// Recompute per-scene body counts and canonical membership digests.
    fn refresh_scene_digests(&mut self) {
        let body_slice = &self.bodies[..self.body_len];
        for scene in &mut self.scenes[..self.scene_len] {
            let mut count = 0u32;
            for b in body_slice {
                if b.sector_id == scene.sector_id {
                    count += 1;
                }
            }
            scene.body_count = count;
            scene.digest = compute_scene_digest(scene.sector_id, body_slice);
        }
    }

    /// Active scenes sorted by ascending `sector_id`.
    pub fn active_scenes(&self) -> &[SceneEntry] {
        &self.scenes[..self.scene_len]
    }

    /// Admitted bodies sorted by ascending `(sector_id, body_id, owner_rid)`.
    pub fn bodies(&self) -> &[SceneBody] {
        &self.bodies[..self.body_len]
    }

    /// Look up one admitted body by `owner_rid`.
    pub fn body_of(&self, owner_rid: u64) -> Option<SceneBody> {
        self.bodies().iter().copied().find(|b| b.owner_rid == owner_rid)
    }

    /// Return the canonical membership digest of `sector_id` (0 if inactive).
    pub fn scene_digest(&self, sector_id: u32) -> u64 {
        self.scene_index(sector_id).map_or(0, |i| self.scenes[i].digest)
    }

    /// Combined 64-bit digest across all active physics scenes.
    pub fn total_digest(&self) -> u64 {
        let mut h = lockstep::mix(self.scene_len as u64);
        for s in self.active_scenes() {
            h = lockstep::mix(h ^ u64::from(s.sector_id));
            h = lockstep::mix(h ^ s.digest);
        }
        h
    }
}

impl<const MAX_SCENES: usize, const MAX_BODIES: usize> Default for SceneTable<MAX_SCENES, MAX_BODIES> {
    /// Default empty scene table.
    fn default() -> Self {
        Self::new()
    }
}

/// Compare observed `(owner_rid, observed_sector_id)` placements against `table`, counting wrong-scene bodies.
pub fn verify_membership<const MAX_SCENES: usize, const MAX_BODIES: usize>(
    table: &SceneTable<MAX_SCENES, MAX_BODIES>,
    observed: &[(u64, u32)],
) -> VerifyReport {
    let mut bad_scene = 0u64;
    for &(owner_rid, obs_sector) in observed {
        match table.body_of(owner_rid) {
            Some(expected) if expected.sector_id == obs_sector => {}
            _ => bad_scene += 1,
        }
    }
    VerifyReport {
        checked_bodies: observed.len() as u64,
        bad_scene,
        active_scenes: table.active_scenes().len() as u32,
        digest: table.total_digest(),
    }
}
