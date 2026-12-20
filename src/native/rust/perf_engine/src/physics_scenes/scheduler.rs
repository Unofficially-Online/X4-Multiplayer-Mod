//! Deterministic parallel sector-scene batching and canonical island/contact ordering.
//! Sorts contacts by `(body_a_rid, body_b_rid, sub_shape_id)` in place via iterative heap sort (`no_std`, zero alloc).
use x4::lockstep;

use super::membership::SceneEntry;

/// Maximum worker shards supported by the physics scene scheduler.
pub const MAX_SHARDS: usize = 8;

/// One worker shard's deterministic batch of active sector physics scenes.
#[derive(Clone, Copy, Debug)]
pub struct SceneBatch<const MAX_SCENES: usize> {
    /// Sector IDs assigned to this worker shard in ascending order.
    sector_ids: [u32; MAX_SCENES],
    /// Number of assigned sectors.
    len: usize,
    /// Sum of body counts across assigned sectors.
    pub total_bodies: u64,
}

impl<const MAX_SCENES: usize> SceneBatch<MAX_SCENES> {
    /// Create an empty shard batch.
    pub const fn new() -> Self {
        Self { sector_ids: [0; MAX_SCENES], len: 0, total_bodies: 0 }
    }

    /// Assigned sector IDs for this shard.
    pub fn sector_ids(&self) -> &[u32] {
        &self.sector_ids[..self.len]
    }

    /// Number of assigned sectors.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when no sectors are assigned to this shard.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Append a sector to this shard batch.
    fn push(&mut self, sector_id: u32, body_count: u32) {
        if self.len < MAX_SCENES {
            self.sector_ids[self.len] = sector_id;
            self.len += 1;
            self.total_bodies += u64::from(body_count);
        }
    }
}

impl<const MAX_SCENES: usize> Default for SceneBatch<MAX_SCENES> {
    /// Default empty scene batch.
    fn default() -> Self {
        Self::new()
    }
}

/// Complete deterministic shard assignment across `1..=MAX_SHARDS` workers.
#[derive(Clone, Copy, Debug)]
pub struct ShardPlan<const MAX_SCENES: usize> {
    /// Per-worker batches (`0..shard_count` are active).
    pub shards: [SceneBatch<MAX_SCENES>; MAX_SHARDS],
    /// Number of active worker shards.
    pub shard_count: usize,
}

impl<const MAX_SCENES: usize> ShardPlan<MAX_SCENES> {
    /// Borrow active shard batches.
    pub fn active_shards(&self) -> &[SceneBatch<MAX_SCENES>] {
        &self.shards[..self.shard_count]
    }
}

/// Sift root down in a `(u32, u32)` `(sector_id, body_count)` max-heap.
fn sift_down_scene_pairs(slice: &mut [(u32, u32)], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].0 > slice[largest].0 {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].0 > slice[largest].0 {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `(sector_id, body_count)` pairs by ascending `sector_id` in place.
fn sort_scene_pairs(pairs: &mut [(u32, u32)]) {
    let len = pairs.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_scene_pairs(pairs, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        pairs.swap(0, end);
        sift_down_scene_pairs(pairs, 0, end);
    }
}

/// Partition active scenes by sorted `sector_id` across `worker_count` shards so distant player sectors run in parallel.
pub fn partition_scenes<const MAX_SCENES: usize>(
    scenes: &[SceneEntry],
    worker_count: usize,
) -> ShardPlan<MAX_SCENES> {
    let shard_count = worker_count.clamp(1, MAX_SHARDS);
    let mut pairs = [(0u32, 0u32); MAX_SCENES];
    let count = scenes.len().min(MAX_SCENES);
    for (i, s) in scenes.iter().take(count).enumerate() {
        pairs[i] = (s.sector_id, s.body_count);
    }
    sort_scene_pairs(&mut pairs[..count]);
    let mut shards = [SceneBatch::<MAX_SCENES>::new(); MAX_SHARDS];
    for (idx, &(sector_id, body_count)) in pairs[..count].iter().enumerate() {
        shards[idx % shard_count].push(sector_id, body_count);
    }
    ShardPlan { shards, shard_count }
}

/// Canonical collision contact pair normalized and sorted before constraint resolution.
#[derive(Clone, Copy, Debug)]
pub struct ContactPair {
    /// Sector scene containing this contact.
    pub sector_id: u32,
    /// First body runtime ID (normalized so `body_a_rid <= body_b_rid`).
    pub body_a_rid: u64,
    /// Second body runtime ID.
    pub body_b_rid: u64,
    /// Deterministic sub-shape identifier within the colliding hull/compound.
    pub sub_shape_id: u32,
    /// Contact penetration depth in meters.
    pub penetration: f32,
    /// Unit contact normal pointing from `body_a` to `body_b`.
    pub normal: [f32; 3],
}

impl PartialEq for ContactPair {
    /// Exact bit-level contact equality for deterministic replay verification.
    fn eq(&self, other: &Self) -> bool {
        self.sector_id == other.sector_id
            && self.body_a_rid == other.body_a_rid
            && self.body_b_rid == other.body_b_rid
            && self.sub_shape_id == other.sub_shape_id
            && self.penetration.to_bits() == other.penetration.to_bits()
            && self.normal[0].to_bits() == other.normal[0].to_bits()
            && self.normal[1].to_bits() == other.normal[1].to_bits()
            && self.normal[2].to_bits() == other.normal[2].to_bits()
    }
}

impl Eq for ContactPair {}

impl ContactPair {
    /// Canonical contact resolution sort key `(sector_id, body_a_rid, body_b_rid, sub_shape_id)`.
    pub const fn sort_key(&self) -> (u32, u64, u64, u32) {
        (self.sector_id, self.body_a_rid, self.body_b_rid, self.sub_shape_id)
    }
}

/// Canonicalize IEEE-754 negative zero to `+0.0` so flipped normals are bit-identical.
fn clean_zero(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

/// Normalize an unordered contact so `body_a_rid <= body_b_rid`, flipping the normal when swapped.
pub fn canonicalize_contact(pair: ContactPair) -> ContactPair {
    if pair.body_a_rid <= pair.body_b_rid {
        return ContactPair {
            normal: [clean_zero(pair.normal[0]), clean_zero(pair.normal[1]), clean_zero(pair.normal[2])],
            ..pair
        };
    }
    ContactPair {
        sector_id: pair.sector_id,
        body_a_rid: pair.body_b_rid,
        body_b_rid: pair.body_a_rid,
        sub_shape_id: pair.sub_shape_id,
        penetration: pair.penetration,
        normal: [clean_zero(-pair.normal[0]), clean_zero(-pair.normal[1]), clean_zero(-pair.normal[2])],
    }
}

/// Sift root down in a `ContactPair` max-heap keyed by `sort_key()`.
fn sift_down_contacts(slice: &mut [ContactPair], mut root: usize, end: usize) {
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

/// Canonicalize and sort `contacts` in place by `(sector_id, body_a_rid, body_b_rid, sub_shape_id)` via heap sort.
pub fn sort_contacts(contacts: &mut [ContactPair]) {
    for c in contacts.iter_mut() {
        *c = canonicalize_contact(*c);
    }
    let len = contacts.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_contacts(contacts, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        contacts.swap(0, end);
        sift_down_contacts(contacts, 0, end);
    }
}

/// Canonical 64-bit digest over a sorted slice of contacts.
pub fn contacts_digest(contacts: &[ContactPair]) -> u64 {
    let mut h = lockstep::mix(contacts.len() as u64);
    for c in contacts {
        h = lockstep::mix(h ^ u64::from(c.sector_id));
        h = lockstep::mix(h ^ c.body_a_rid);
        h = lockstep::mix(h ^ c.body_b_rid);
        h = lockstep::mix(h ^ (u64::from(c.sub_shape_id) << 32 | u64::from(c.penetration.to_bits())));
    }
    h
}

/// Deterministic simulation island descriptor within a sector physics scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IslandRef {
    /// Sector scene hosting this island.
    pub sector_id: u32,
    /// Smallest runtime ID of any body in the island.
    pub min_body_rid: u64,
    /// Number of bodies in the island.
    pub body_count: u32,
    /// First index in the scene's sorted contact buffer.
    pub first_contact: u32,
    /// Number of contacts in this island.
    pub contact_count: u32,
}

impl IslandRef {
    /// Canonical island solve order key `(sector_id, min_body_rid, body_count)`.
    pub const fn sort_key(&self) -> (u32, u64, u32) {
        (self.sector_id, self.min_body_rid, self.body_count)
    }
}

/// Sift root down in an `IslandRef` max-heap keyed by `sort_key()`.
fn sift_down_islands(slice: &mut [IslandRef], mut root: usize, end: usize) {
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

/// Sort `islands` in place by `(sector_id, min_body_rid, body_count)` via iterative heap sort.
pub fn sort_islands(islands: &mut [IslandRef]) {
    let len = islands.len();
    if len < 2 {
        return;
    }
    let mut start = len / 2;
    while start > 0 {
        start -= 1;
        sift_down_islands(islands, start, len);
    }
    let mut end = len;
    while end > 1 {
        end -= 1;
        islands.swap(0, end);
        sift_down_islands(islands, 0, end);
    }
}
