//! Layer 2 — Creator-keyed deterministic runtime IDs (`no_std`, zero intra-sector cascade).
//! Derives LuaJIT-exact `< 2^53` IDs from `(tick, creator_rid, class_id, per_creator_seq)`.

use x4::lockstep;

use super::pools::{EntityCategory, PersistenceClass, SECTOR_SHIFT, TAG_SHIFT};

/// Payload bit width for Layer 2 creator-keyed IDs (`bits 41..=0`; `4.4 trillion` slots per lane).
pub const CREATOR_PAYLOAD_BITS: u32 = 42;
/// Bitmask selecting the 42-bit creator-keyed payload (`(1 << 42) - 1`).
pub const CREATOR_PAYLOAD_MASK: u64 = (1u64 << CREATOR_PAYLOAD_BITS) - 1;
/// Maximum bounded deterministic probe attempts when `is_occupied(candidate)` is true.
pub const MAX_PROBE_STEPS: u32 = 64;
/// Default power-of-two capacity of the zero-allocation per-creator sequence ring.
pub const DEFAULT_SEQ_RING_CAP: usize = 512;

/// Maximum open-addressing probe steps inside `CreatorSeqRing`.
const MAX_RING_PROBES: usize = 16;
/// Domain separation salt for creator-keyed ID hashing (ASCII `"X4RIDCR2"`).
const CREATOR_DOMAIN: u64 = 0x5834_5249_4443_5232; // x4_build_table: not an RVA
/// Odd golden-ratio probe stride coprime to `2^42` so probes never cycle early.
const PROBE_STRIDE: u64 = 0x9e37_79b9_7f4a_7c15; // x4_build_table: not an RVA
/// Domain salt for hashing `(tick, creator_rid, class_id)` ring lookup keys.
const RING_HASH_SALT: u64 = 0x5834_5249_4453_4551; // x4_build_table: not an RVA

/// Fail-closed error returned by Layer 2 creator-keyed ID assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatorHashError {
    /// All `MAX_PROBE_STEPS` deterministic fallback candidates were already occupied.
    ProbeExhausted,
    /// Fixed-capacity `CreatorSeqRing` probe window was saturated with current-tick entries.
    SeqTableFull,
}

/// Successful output of Layer 2 deterministic creator-keyed ID assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreatorAssign {
    /// Deterministic LuaJIT-exact runtime ID (`< 2^53` and disjoint from X4 vanilla `< 2^41`).
    pub rid: u64,
    /// Number of collision linear-probe hops required (`0` when first candidate was free).
    pub probes: u32,
    /// Per-creator sequence ordinal consumed for this spawn.
    pub seq: u32,
}

/// Pack a Layer 2 creator-keyed ID (`tag 4..=6`, 8-bit `sector_slot`, non-zero 42-bit `payload`).
pub const fn pack_creator_rid(class: PersistenceClass, sector_slot: u8, payload: u64) -> u64 {
    let masked = payload & CREATOR_PAYLOAD_MASK;
    let non_zero = if masked == 0 { 1 } else { masked };
    ((class.creator_tag() as u64) << TAG_SHIFT) | ((sector_slot as u64) << SECTOR_SHIFT) | non_zero
}

/// Compute the deterministic non-zero 42-bit base payload from `(tick, creator_rid, class_id, seq)`.
pub const fn hash_creator_payload(tick: u64, creator_rid: u64, class_id: u32, per_creator_seq: u32) -> u64 {
    let h = lockstep::mix(CREATOR_DOMAIN ^ tick);
    let h = lockstep::mix(h ^ creator_rid);
    let cls_seq = ((class_id as u64) << 32) | (per_creator_seq as u64);
    let payload = lockstep::mix(h ^ cls_seq) & CREATOR_PAYLOAD_MASK;
    if payload == 0 { 1 } else { payload }
}

/// Compute the `step`-th deterministic candidate ID in `(class, sector_slot)` for bounded probing.
pub const fn probe_candidate(class: PersistenceClass, sector_slot: u8, base_payload: u64, step: u32) -> u64 {
    let payload = if step == 0 {
        base_payload
    } else {
        base_payload.wrapping_add((step as u64).wrapping_mul(PROBE_STRIDE)) & CREATOR_PAYLOAD_MASK
    };
    pack_creator_rid(class, sector_slot, payload)
}

/// Assign a creator-keyed ID in an explicit `(class, sector_slot)` lane with bounded collision probing.
pub fn assign_creator_id_in_lane<F>(
    class: PersistenceClass,
    sector_slot: u8,
    tick: u64,
    creator_rid: u64,
    class_id: u32,
    per_creator_seq: u32,
    mut is_occupied: F,
) -> Result<CreatorAssign, CreatorHashError>
where
    F: FnMut(u64) -> bool,
{
    let base = hash_creator_payload(tick, creator_rid, class_id, per_creator_seq);
    for step in 0..MAX_PROBE_STEPS {
        let candidate = probe_candidate(class, sector_slot, base, step);
        if !is_occupied(candidate) {
            return Ok(CreatorAssign { rid: candidate, probes: step, seq: per_creator_seq });
        }
    }
    Err(CreatorHashError::ProbeExhausted)
}

/// Assign a creator-keyed ID using `class_id` (low nibble = category, bits `8..=15` = sector slot).
pub fn assign_creator_id<F>(
    tick: u64,
    creator_rid: u64,
    class_id: u32,
    per_creator_seq: u32,
    is_occupied: F,
) -> Result<CreatorAssign, CreatorHashError>
where
    F: FnMut(u64) -> bool,
{
    let category = EntityCategory::from_u8((class_id & 0x0f) as u8);
    let sector_slot = ((class_id >> 8) & 0xff) as u8;
    assign_creator_id_in_lane(
        category.persistence_class(),
        sector_slot,
        tick,
        creator_rid,
        class_id,
        per_creator_seq,
        is_occupied,
    )
}

/// One fixed-size slot in `CreatorSeqRing` tracking `(tick, creator_rid, class_id) -> next_seq`.
#[derive(Clone, Copy, Debug)]
struct SeqSlot {
    /// Simulation tick for which this sequence counter is active.
    tick: u64,
    /// Runtime ID of the creating entity.
    creator_rid: u64,
    /// Entity spawn class identifier.
    class_id: u32,
    /// Next 0-based sequence ordinal to issue on this tick.
    next_seq: u32,
    /// `true` when this slot holds a live `(tick, creator_rid, class_id)` entry.
    occupied: bool,
}

impl SeqSlot {
    /// Empty sequence slot for const `.bss` initialization.
    const EMPTY: Self = Self { tick: 0, creator_rid: 0, class_id: 0, next_seq: 0, occupied: false };
}

/// Zero-allocation O(1) ring tracking `(tick, creator_rid, class_id) -> seq` with lazy tick recycling.
#[derive(Clone, Copy, Debug)]
pub struct CreatorSeqRing<const CAP: usize = DEFAULT_SEQ_RING_CAP> {
    /// Open-addressed fixed array (`CAP` must be a non-zero power of two).
    slots: [SeqSlot; CAP],
}

impl<const CAP: usize> CreatorSeqRing<CAP> {
    /// Const-initialize an empty per-creator sequence ring in `.bss`.
    pub const fn new() -> Self {
        Self { slots: [SeqSlot::EMPTY; CAP] }
    }

    /// Clear every slot in the sequence ring.
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            *slot = SeqSlot::EMPTY;
        }
    }

    /// Return the next 0-based `per_creator_seq` for `(tick, creator_rid, class_id)` in O(1).
    /// Lazily recycles any probe slot belonging to an earlier tick (`slot.tick < tick`).
    pub fn next_seq(&mut self, tick: u64, creator_rid: u64, class_id: u32) -> Result<u32, CreatorHashError> {
        let mask = CAP - 1;
        let h = lockstep::mix(RING_HASH_SALT ^ tick ^ creator_rid ^ u64::from(class_id));
        let start = (h as usize) & mask;
        let mut recycle_idx: Option<usize> = None;

        for step in 0..MAX_RING_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = &mut self.slots[idx];
            if !slot.occupied {
                let target = recycle_idx.unwrap_or(idx);
                self.slots[target] = SeqSlot { tick, creator_rid, class_id, next_seq: 1, occupied: true };
                return Ok(0);
            }
            if slot.tick == tick && slot.creator_rid == creator_rid && slot.class_id == class_id {
                let seq = slot.next_seq;
                slot.next_seq = seq.saturating_add(1);
                return Ok(seq);
            }
            if slot.tick < tick && recycle_idx.is_none() {
                recycle_idx = Some(idx);
            }
        }

        if let Some(target) = recycle_idx {
            self.slots[target] = SeqSlot { tick, creator_rid, class_id, next_seq: 1, occupied: true };
            return Ok(0);
        }
        Err(CreatorHashError::SeqTableFull)
    }

    /// Allocate the next per-creator sequence ordinal and compute its deterministic creator-keyed ID.
    pub fn assign_next<F>(
        &mut self,
        class: PersistenceClass,
        sector_slot: u8,
        tick: u64,
        creator_rid: u64,
        class_id: u32,
        is_occupied: F,
    ) -> Result<CreatorAssign, CreatorHashError>
    where
        F: FnMut(u64) -> bool,
    {
        let seq = self.next_seq(tick, creator_rid, class_id)?;
        assign_creator_id_in_lane(class, sector_slot, tick, creator_rid, class_id, seq, is_occupied)
    }
}

impl<const CAP: usize> Default for CreatorSeqRing<CAP> {
    /// Construct an empty `CreatorSeqRing`.
    fn default() -> Self {
        Self::new()
    }
}
