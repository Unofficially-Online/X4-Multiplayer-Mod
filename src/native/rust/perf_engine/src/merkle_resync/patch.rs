//! Compact POD diff records and canonical zero-allocation in-place batch applier.
//! Includes AI script `WakePatch` records to close `own-snap-25` wake-timer drift gaps.

use x4::lockstep;

/// Default fixed capacity of a `DiffBatch` when the caller omits `CAP`.
pub const DEFAULT_BATCH_CAP: usize = 256;

/// Domain salt for hashing `EntityPatch` records (ASCII "X4MRKENT").
const ENTITY_DOMAIN: u64 = 0x5834_4d52_4b45_4e54;
/// Domain salt for hashing `WakePatch` records (ASCII "X4MRKWAK").
const WAKE_DOMAIN: u64 = 0x5834_4d52_4b57_414b;
/// Domain salt for hashing a full `DiffBatch` (ASCII "X4MRKBAT").
const BATCH_DOMAIN: u64 = 0x5834_4d52_4b42_4154;

/// Compact motion, health, and order state patch for one diverging entity.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct EntityPatch {
    /// Canonical runtime object ID.
    pub rid: u64,
    /// Authoritative sector index.
    pub sector_id: u16,
    /// Entity state flags (active, docked, tempzone, etc.).
    pub flags: u16,
    /// Authoritative world-space position `(x, y, z)`.
    pub pos: [f64; 3],
    /// Authoritative linear velocity `(vx, vy, vz)`.
    pub vel: [f32; 3],
    /// Authoritative hull value.
    pub hull: f32,
    /// Authoritative shield value.
    pub shield: f32,
    /// Authoritative high-level AI order tag.
    pub order_tag: u32,
}

impl EntityPatch {
    /// Zeroed placeholder entity patch.
    pub const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        flags: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        hull: 0.0,
        shield: 0.0,
        order_tag: 0,
    };

    /// Compute a bit-exact deterministic digest over every field of this entity patch.
    pub fn digest(&self) -> u64 {
        let meta =
            (u64::from(self.sector_id) << 48) | (u64::from(self.flags) << 32) | u64::from(self.order_tag);
        let vel_xy = (u64::from(self.vel[0].to_bits()) << 32) | u64::from(self.vel[1].to_bits());
        let vel_z_hull = (u64::from(self.vel[2].to_bits()) << 32) | u64::from(self.hull.to_bits());
        let mut h = lockstep::mix(ENTITY_DOMAIN ^ self.rid);
        h = lockstep::mix(h ^ meta);
        h = lockstep::mix(h ^ self.pos[0].to_bits());
        h = lockstep::mix(h ^ self.pos[1].to_bits());
        h = lockstep::mix(h ^ self.pos[2].to_bits());
        h = lockstep::mix(h ^ vel_xy);
        h = lockstep::mix(h ^ vel_z_hull);
        lockstep::mix(h ^ u64::from(self.shield.to_bits()))
    }
}

/// AI script execution-state patch closing tick-level wake-timer drift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct WakePatch {
    /// Runtime ID of the entity owning the AI script context.
    pub owner_rid: u64,
    /// Deterministic script identifier.
    pub script_id: u32,
    /// Script instruction pointer (program counter).
    pub pc: u32,
    /// Authoritative simulation tick on which the script next wakes.
    pub wake_tick: u64,
}

impl WakePatch {
    /// Zeroed placeholder wake patch.
    pub const EMPTY: Self = Self { owner_rid: 0, script_id: 0, pc: 0, wake_tick: 0 };

    /// Compute a bit-exact deterministic digest over every field of this wake patch.
    pub const fn digest(&self) -> u64 {
        let sp = ((self.script_id as u64) << 32) | (self.pc as u64);
        let h = lockstep::mix(WAKE_DOMAIN ^ self.owner_rid);
        let h = lockstep::mix(h ^ sp);
        lockstep::mix(h ^ self.wake_tick)
    }
}

/// One atomic diff record inside a resync batch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiffKind {
    /// In-place motion, health, and order repair for an entity.
    Entity(EntityPatch),
    /// In-place AI script wake timer and program-counter repair.
    ScriptWake(WakePatch),
    /// Removal of an entity that exists only on the diverging client.
    RemoveClientOnly(u64),
    /// Unrepairable structural split requiring fail-closed full resync.
    StructuralUnrepairable(u64),
}

impl DiffKind {
    /// Return the primary runtime ID associated with this diff record.
    pub const fn rid(&self) -> u64 {
        match self {
            Self::Entity(p) => p.rid,
            Self::ScriptWake(w) => w.owner_rid,
            Self::RemoveClientOnly(rid) => *rid,
            Self::StructuralUnrepairable(rid) => *rid,
        }
    }

    /// Return the canonical precedence rank of this record kind for tie-breaking on equal `rid`.
    pub const fn kind_rank(&self) -> u8 {
        match self {
            Self::Entity(_) => 0,
            Self::ScriptWake(_) => 1,
            Self::RemoveClientOnly(_) => 2,
            Self::StructuralUnrepairable(_) => 3,
        }
    }

    /// Return the canonical total-order sort key `(rid, kind_rank, sub_a, sub_b)`.
    pub const fn sort_key(&self) -> (u64, u8, u32, u32) {
        match self {
            Self::Entity(p) => (p.rid, 0, p.sector_id as u32, p.order_tag),
            Self::ScriptWake(w) => (w.owner_rid, 1, w.script_id, w.pc),
            Self::RemoveClientOnly(rid) => (*rid, 2, 0, 0),
            Self::StructuralUnrepairable(rid) => (*rid, 3, 0, 0),
        }
    }

    /// Return a deterministic digest representing this diff record.
    pub fn digest(&self) -> u64 {
        match self {
            Self::Entity(p) => lockstep::mix(p.digest() ^ 1),
            Self::ScriptWake(w) => lockstep::mix(w.digest() ^ 2),
            Self::RemoveClientOnly(rid) => lockstep::mix(rid.wrapping_mul(3) ^ 3),
            Self::StructuralUnrepairable(rid) => lockstep::mix(rid.wrapping_mul(5) ^ 4),
        }
    }
}

/// Summary of records applied by a single in-place canonical diff pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplyReport {
    /// Number of `EntityPatch` records applied.
    pub entities_applied: u32,
    /// Number of `WakePatch` records applied.
    pub wakes_applied: u32,
    /// Number of client-only entity removals applied.
    pub removals_applied: u32,
    /// True if an unrepairable record or overflow aborted the pass fail-closed.
    pub aborted_unrepairable: bool,
}

/// Restore max-heap order downward from `root` within `slice[..end]` using canonical sort keys.
fn sift_down(slice: &mut [DiffKind], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let right = left + 1;
        let mut largest = root;
        if slice[left].sort_key() > slice[largest].sort_key() {
            largest = left;
        }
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

/// Fixed-capacity `no_std` buffer of diff records sorted and applied in canonical order.
#[derive(Clone)]
pub struct DiffBatch<const CAP: usize = DEFAULT_BATCH_CAP> {
    /// Backing POD array; indices `0..len` hold live records.
    records: [DiffKind; CAP],
    /// Number of live records currently stored in `records`.
    len: usize,
    /// Set if any `push` failed due to capacity exhaustion (treated as unrepairable).
    overflowed: bool,
}

impl<const CAP: usize> DiffBatch<CAP> {
    /// Sentinel value used to initialize unused backing array slots.
    const EMPTY_SLOT: DiffKind = DiffKind::RemoveClientOnly(0);

    /// Construct an empty diff batch with capacity `CAP`.
    pub const fn new() -> Self {
        Self { records: [Self::EMPTY_SLOT; CAP], len: 0, overflowed: false }
    }

    /// Remove all records and clear any overflow flag.
    pub fn clear(&mut self) {
        self.len = 0;
        self.overflowed = false;
    }

    /// Return the number of buffered diff records.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Return true when no records are buffered.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return the fixed record capacity `CAP`.
    pub const fn capacity(&self) -> usize {
        CAP
    }

    /// Return true if a previous `push` exceeded `CAP`.
    pub const fn overflowed(&self) -> bool {
        self.overflowed
    }

    /// Append one diff record; marks the batch overflowed and returns false if full.
    pub fn push(&mut self, record: DiffKind) -> bool {
        if self.len >= CAP {
            self.overflowed = true;
            return false;
        }
        self.records[self.len] = record;
        self.len += 1;
        true
    }

    /// Borrow the buffered diff records as a slice.
    pub fn as_slice(&self) -> &[DiffKind] {
        &self.records[..self.len]
    }

    /// Borrow the buffered diff records mutably as a slice.
    pub fn as_mut_slice(&mut self) -> &mut [DiffKind] {
        &mut self.records[..self.len]
    }

    /// Count how many `StructuralUnrepairable` records are currently buffered.
    pub fn unrepairable_count(&self) -> usize {
        self.records[..self.len].iter().filter(|r| matches!(r, DiffKind::StructuralUnrepairable(_))).count()
    }

    /// Return true if any `StructuralUnrepairable` record or capacity overflow requires full resync.
    pub fn has_unrepairable(&self) -> bool {
        if self.overflowed {
            return true;
        }
        self.records[..self.len].iter().any(|r| matches!(r, DiffKind::StructuralUnrepairable(_)))
    }

    /// Sort all buffered records in place by `(rid, kind_rank)` via iterative heap sort.
    pub fn sort_canonical(&mut self) {
        let n = self.len;
        if n <= 1 {
            return;
        }
        let slice = &mut self.records[..n];
        let mut start = n / 2;
        while start > 0 {
            start -= 1;
            sift_down(slice, start, n);
        }
        let mut end = n;
        while end > 1 {
            end -= 1;
            slice.swap(0, end);
            sift_down(slice, 0, end);
        }
    }

    /// Sort canonically and visit each record in place; aborts fail-closed if unrepairable.
    pub fn apply_in_place<F>(&mut self, mut visitor: F) -> ApplyReport
    where
        F: FnMut(&DiffKind),
    {
        let mut report = ApplyReport::default();
        if self.has_unrepairable() {
            report.aborted_unrepairable = true;
            return report;
        }
        self.sort_canonical();
        for record in &self.records[..self.len] {
            visitor(record);
            match record {
                DiffKind::Entity(_) => report.entities_applied += 1,
                DiffKind::ScriptWake(_) => report.wakes_applied += 1,
                DiffKind::RemoveClientOnly(_) => report.removals_applied += 1,
                DiffKind::StructuralUnrepairable(_) => {
                    report.aborted_unrepairable = true;
                    break;
                }
            }
        }
        report
    }

    /// Compute a canonical digest over all buffered records in their current order.
    pub fn batch_digest(&self) -> u64 {
        let mut acc = lockstep::mix(BATCH_DOMAIN ^ (self.len as u64));
        for record in &self.records[..self.len] {
            acc = lockstep::mix(acc ^ record.digest());
        }
        acc
    }
}

impl<const CAP: usize> Default for DiffBatch<CAP> {
    /// Construct an empty `DiffBatch`.
    fn default() -> Self {
        Self::new()
    }
}
