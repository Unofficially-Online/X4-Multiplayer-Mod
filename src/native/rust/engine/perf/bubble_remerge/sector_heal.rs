//! Part 3 — Bounded-budget 2-round per-sector Merkle re-merge reconciliation and orphan RID mapping.
//! Converges transforms, velocities, and health/shields in place on bubble merge ticks; fails closed on overflow.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{id_registry, universe_id};
use x4::lockstep;

use super::autoid_lane::{LANE_TAG_EPHEMERAL, LUA_EXACT_ID_LIMIT, VANILLA_ID_LIMIT};
use super::puppet_sync::PuppetEntityDelta;

/// Maximum per-sector entities patched in place on a single bubble merge before escalating fail-closed.
pub(super) const MAX_HEAL_ENTITIES_PER_MERGE: usize = 32;
/// Maximum entities audited per side in one sector reconciliation pass (fixed `#![no_std]` stack scratch).
pub(super) const MAX_SECTOR_ENTITIES: usize = 128;
/// Maximum convergence verification rounds (`Round 1` patch + `Round 2` post-apply verify).
pub(super) const MAX_HEAL_ROUNDS: u8 = 2;
/// Default power-of-two capacity of the bidirectional `OrphanRidMap`.
pub(super) const DEFAULT_ORPHAN_MAP_CAP: usize = 256;
/// Maximum open-addressing probe window inside `OrphanRidMap`.
const MAX_MAP_PROBES: usize = 32;

/// Layer 2 creator-keyed ephemeral tag matching `perf_engine::resilient_ids::LANE_TAG_CREATOR_EPHEMERAL`.
const LANE_TAG_CREATOR_EPHEMERAL: u64 = 4;
/// Bit shift of the 3-bit resilient ID namespace tag (`bits 52..=50`).
const TAG_SHIFT: u32 = 50;
/// `runtime_ids` view local block (`block 30`) and UI local block (`block 31`).
const LOCAL_VIEW_BLOCK: u32 = 30;
/// `runtime_ids` UI local block (`block 31`).
const LOCAL_UI_BLOCK: u32 = 31;

/// Domain salt for computing canonical per-sector Merkle leaf digests.
const SECTOR_MERKLE_SALT: u64 = 0x5834_4252_4d4d_524b; // x4_build_table: not an RVA
/// Domain salt for forward `authority_rid -> local_rid` hashing.
const FWD_SALT: u64 = 0x5834_4252_4d46_5744; // x4_build_table: not an RVA
/// Domain salt for reverse `local_rid -> authority_rid` hashing.
const REV_SALT: u64 = 0x5834_4252_4d52_4556; // x4_build_table: not an RVA

/// Cumulative bubble merge sectors healed in place (`brm_merges_healed`).
static MERGES_HEALED: AtomicU64 = AtomicU64::new(0);
/// Cumulative transient/orphan entity IDs mapped cleanly during merges (`brm_orphans_mapped`).
static ORPHANS_MAPPED: AtomicU64 = AtomicU64::new(0);
/// Cumulative fail-closed escalations to full resync (`brm_escalated`).
static ESCALATED: AtomicU64 = AtomicU64::new(0);

/// Return `true` when `rid` is a transient ephemeral resilient ID or a local block-30/31 `AutoIDMap` ID.
pub(super) const fn is_ephemeral_or_local_rid(rid: u64) -> bool {
    if rid == 0 || rid >= LUA_EXACT_ID_LIMIT {
        return false;
    }
    if rid >= VANILLA_ID_LIMIT {
        let tag = (rid >> TAG_SHIFT) & 0x7;
        return tag == LANE_TAG_EPHEMERAL || tag == LANE_TAG_CREATOR_EPHEMERAL;
    }
    let slot = (rid as u32) & universe_id::INDEX_MASK;
    if slot == 0 {
        return false;
    }
    let block = (slot - 1) >> id_registry::proposed::UNIVERSE_ID_BLOCK_SHIFT;
    block == LOCAL_VIEW_BLOCK || block == LOCAL_UI_BLOCK
}

/// Fail-closed reason why a bubble re-merge sector could not converge in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EscalateCause {
    /// Non-ephemeral structural or persistent entity missing/extra without an `OrphanRidMap` link.
    StructuralEntityMissing,
    /// Required in-place patches exceeded `MAX_HEAL_ENTITIES_PER_MERGE` (`32`).
    BudgetExceeded,
    /// Input sector snapshot exceeded fixed `#![no_std]` `MAX_SECTOR_ENTITIES` scratch capacity.
    SectorOverflow,
    /// Post-apply Round 2 Merkle root still diverged from the authority's canonical sector root.
    PostHealRootMismatch,
}

/// Terminal result of one 2-round per-sector bubble re-merge reconciliation pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MergeOutcome {
    /// Sector Merkle roots matched bit-for-bit before any patch was needed.
    AlreadyConverged {
        /// Canonical 64-bit sector Merkle root.
        root: u64,
    },
    /// Sector converged bit-exact in place within the bounded work budget (zero full reload).
    Converged {
        /// Round (`1..=2`) on which bit-exact convergence was confirmed.
        round: u8,
        /// Number of entities whose transform/velocity/health were patched in place.
        patched: u32,
        /// Number of transient/orphan IDs mapped or quarantined cleanly.
        orphans_mapped: u32,
        /// Verified post-heal canonical 64-bit sector Merkle root.
        root: u64,
    },
    /// Fail-closed escalation back to standard full resync.
    EscalateResync {
        /// Structured reason why in-place merge reconciliation aborted.
        cause: EscalateCause,
        /// Diverging entity runtime ID (`0` on capacity/budget overflow).
        rid: u64,
    },
}

/// Open-addressed slot occupancy state inside `OrphanRidMap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum SlotState {
    /// Empty slot terminating probe chains.
    Empty = 0,
    /// Live `(key -> val, generation)` mapping.
    Occupied = 1,
    /// Deleted entry preserving probe chains until compaction.
    Tombstone = 2,
    /// Transient marker used by O(1)-stack in-place tombstone compaction.
    Relocating = 3,
}

/// One open-addressed hash slot inside `OrphanRidMap`.
#[derive(Clone, Copy, Debug)]
struct MapSlot {
    /// Lookup key (`authority_rid` in forward half, `local_rid` in reverse half).
    key: u64,
    /// Mapped partner ID.
    val: u64,
    /// Monotonic generation issued when this binding was inserted.
    generation: u32,
    /// Slot occupancy state.
    state: SlotState,
}

impl MapSlot {
    /// Empty slot constant for `.bss` initialization.
    const EMPTY: Self = Self { key: 0, val: 0, generation: 0, state: SlotState::Empty };
}

/// Fixed-capacity O(1) bidirectional `authority_rid <-> local_rid` map for split-bubble orphan healing.
#[derive(Clone, Copy, Debug)]
pub(super) struct OrphanRidMap<const CAP: usize = DEFAULT_ORPHAN_MAP_CAP> {
    /// Forward table (`authority_rid -> local_rid`).
    fwd: [MapSlot; CAP],
    /// Reverse table (`local_rid -> authority_rid`).
    rev: [MapSlot; CAP],
    /// Number of currently active bidirectional links.
    live: usize,
    /// Tombstone count awaiting compaction.
    tombstones: usize,
    /// Next monotonic generation tag.
    next_gen: u32,
    /// Cumulative compaction passes completed.
    compactions: u32,
}

impl<const CAP: usize> OrphanRidMap<CAP> {
    /// Const-initialize an empty `OrphanRidMap` in `.bss`.
    pub(super) const fn new() -> Self {
        Self {
            fwd: [MapSlot::EMPTY; CAP],
            rev: [MapSlot::EMPTY; CAP],
            live: 0,
            tombstones: 0,
            next_gen: 1,
            compactions: 0,
        }
    }

    /// Clear all bindings, tombstones, and counters.
    pub(super) fn clear(&mut self) {
        for s in &mut self.fwd {
            *s = MapSlot::EMPTY;
        }
        for s in &mut self.rev {
            *s = MapSlot::EMPTY;
        }
        self.live = 0;
        self.tombstones = 0;
        self.next_gen = 1;
        self.compactions = 0;
    }

    /// Return the number of active bidirectional mappings.
    #[allow(dead_code)]
    pub(super) const fn len(&self) -> usize {
        self.live
    }

    /// Return the number of in-place tombstone compactions completed.
    #[allow(dead_code)]
    pub(super) const fn compactions(&self) -> u32 {
        self.compactions
    }

    /// Compute the home bucket index in `0..CAP` for `key`.
    #[inline]
    fn bucket(key: u64, salt: u64) -> usize {
        (lockstep::mix(salt ^ key) as usize) & (CAP - 1)
    }

    /// Look up `key` in `table` in O(1), returning `(index, val, generation)` if live.
    fn find(table: &[MapSlot; CAP], key: u64, salt: u64) -> Option<(usize, u64, u32)> {
        let mask = CAP - 1;
        let start = Self::bucket(key, salt);
        for step in 0..MAX_MAP_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = table[idx];
            match slot.state {
                SlotState::Empty => return None,
                SlotState::Occupied if slot.key == key => return Some((idx, slot.val, slot.generation)),
                SlotState::Occupied | SlotState::Tombstone | SlotState::Relocating => {}
            }
        }
        None
    }

    /// Find an insertion index for a new key in `table`, reusing the first tombstone seen.
    fn find_insert(table: &[MapSlot; CAP], key: u64, salt: u64) -> Option<(usize, bool)> {
        let mask = CAP - 1;
        let start = Self::bucket(key, salt);
        let mut tomb: Option<usize> = None;
        for step in 0..MAX_MAP_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            match table[idx].state {
                SlotState::Empty => return Some(tomb.map_or((idx, false), |t| (t, true))),
                SlotState::Tombstone if tomb.is_none() => tomb = Some(idx),
                SlotState::Occupied | SlotState::Tombstone | SlotState::Relocating => {}
            }
        }
        tomb.map(|t| (t, true))
    }

    /// Look up the local client ID bound to `authority_rid` in O(1).
    pub(super) fn lookup_local(&self, authority_rid: u64) -> Option<u64> {
        Self::find(&self.fwd, authority_rid, FWD_SALT).map(|(_, v, _)| v)
    }

    /// Look up the authority ID bound to `local_rid` in O(1).
    pub(super) fn lookup_authority(&self, local_rid: u64) -> Option<u64> {
        Self::find(&self.rev, local_rid, REV_SALT).map(|(_, v, _)| v)
    }

    /// Insert a bidirectional `authority_rid <-> local_rid` mapping; returns `None` on conflict/full.
    pub(super) fn insert(&mut self, authority_rid: u64, local_rid: u64) -> Option<u32> {
        if authority_rid == 0
            || local_rid == 0
            || authority_rid >= LUA_EXACT_ID_LIMIT
            || local_rid >= LUA_EXACT_ID_LIMIT
        {
            return None;
        }
        if let Some((_, existing, generation)) = Self::find(&self.fwd, authority_rid, FWD_SALT) {
            return (existing == local_rid).then_some(generation);
        }
        if Self::find(&self.rev, local_rid, REV_SALT).is_some() || (self.live + 1) * 4 > CAP * 3 {
            return None;
        }
        if self.tombstones >= (CAP / 4).max(1) {
            self.compact();
        }
        let (fi, reused) = Self::find_insert(&self.fwd, authority_rid, FWD_SALT)?;
        let (ri, _) = Self::find_insert(&self.rev, local_rid, REV_SALT)?;
        let generation = self.next_gen;
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        self.fwd[fi] = MapSlot { key: authority_rid, val: local_rid, generation, state: SlotState::Occupied };
        self.rev[ri] = MapSlot { key: local_rid, val: authority_rid, generation, state: SlotState::Occupied };
        self.live += 1;
        if reused && self.tombstones > 0 {
            self.tombstones -= 1;
        }
        Some(generation)
    }

    /// Remove the bidirectional link for `authority_rid`, compacting tombstones automatically.
    #[allow(dead_code)]
    pub(super) fn remove_authority(&mut self, authority_rid: u64) -> Option<u64> {
        let (fi, local_rid, _) = Self::find(&self.fwd, authority_rid, FWD_SALT)?;
        self.fwd[fi] = MapSlot { state: SlotState::Tombstone, ..MapSlot::EMPTY };
        if let Some((ri, _, _)) = Self::find(&self.rev, local_rid, REV_SALT) {
            self.rev[ri] = MapSlot { state: SlotState::Tombstone, ..MapSlot::EMPTY };
        }
        self.live = self.live.saturating_sub(1);
        self.tombstones += 1;
        if self.tombstones >= (CAP / 4).max(1) {
            self.compact();
        }
        Some(local_rid)
    }

    /// Scrub all tombstones from both halves in place with O(1) extra stack space.
    pub(super) fn compact(&mut self) {
        Self::compact_half(&mut self.fwd, FWD_SALT);
        Self::compact_half(&mut self.rev, REV_SALT);
        self.tombstones = 0;
        self.compactions = self.compactions.wrapping_add(1);
    }

    /// In-place rehash of one half-table eliminating every tombstone.
    fn compact_half(table: &mut [MapSlot; CAP], salt: u64) {
        let mask = CAP - 1;
        for slot in table.iter_mut() {
            match slot.state {
                SlotState::Tombstone => *slot = MapSlot::EMPTY,
                SlotState::Occupied => slot.state = SlotState::Relocating,
                SlotState::Empty | SlotState::Relocating => {}
            }
        }
        for i in 0..CAP {
            while table[i].state == SlotState::Relocating {
                let mut cur = table[i];
                table[i] = MapSlot::EMPTY;
                cur.state = SlotState::Occupied;
                loop {
                    let start = Self::bucket(cur.key, salt);
                    let mut placed = false;
                    for step in 0..CAP {
                        let idx = (start + step) & mask;
                        match table[idx].state {
                            SlotState::Empty => {
                                table[idx] = cur;
                                placed = true;
                                break;
                            }
                            SlotState::Relocating => {
                                core::mem::swap(&mut table[idx], &mut cur);
                                cur.state = SlotState::Occupied;
                                break;
                            }
                            SlotState::Occupied | SlotState::Tombstone => {}
                        }
                    }
                    if placed {
                        break;
                    }
                }
            }
        }
    }
}

/// Compute a bit-exact 64-bit leaf digest for one `PuppetEntityDelta` under canonical `rid`.
fn entity_leaf_hash(canonical_rid: u64, d: &PuppetEntityDelta) -> u64 {
    let mut h = lockstep::mix(SECTOR_MERKLE_SALT ^ canonical_rid);
    h = lockstep::mix(h ^ ((u64::from(d.sector_id) << 32) | u64::from(d.quat_packed)));
    let p01 = (u64::from(d.pos[0].to_bits()) << 32) | u64::from(d.pos[1].to_bits());
    let p2v0 = (u64::from(d.pos[2].to_bits()) << 32) | u64::from(d.vel[0].to_bits());
    let v12 = (u64::from(d.vel[1].to_bits()) << 32) | u64::from(d.vel[2].to_bits());
    let meta = (u64::from(d.hull_pct) << 24)
        | (u64::from(d.shield_pct) << 16)
        | (u64::from(d.order_tag) << 8)
        | u64::from(d.flags);
    h = lockstep::mix(h ^ p01);
    h = lockstep::mix(h ^ p2v0);
    h = lockstep::mix(h ^ v12);
    lockstep::mix(h ^ meta)
}

/// Return `true` when every state field (excluding `rid`) matches bit-for-bit.
fn state_bit_eq(a: &PuppetEntityDelta, b: &PuppetEntityDelta) -> bool {
    a.sector_id == b.sector_id
        && a.pos[0].to_bits() == b.pos[0].to_bits()
        && a.pos[1].to_bits() == b.pos[1].to_bits()
        && a.pos[2].to_bits() == b.pos[2].to_bits()
        && a.vel[0].to_bits() == b.vel[0].to_bits()
        && a.vel[1].to_bits() == b.vel[1].to_bits()
        && a.vel[2].to_bits() == b.vel[2].to_bits()
        && a.quat_packed == b.quat_packed
        && a.hull_pct == b.hull_pct
        && a.shield_pct == b.shield_pct
        && a.order_tag == b.order_tag
        && a.flags == b.flags
}

/// Sort `(canonical_rid, leaf_hash)` pairs ascending by `canonical_rid` via iterative heap sort.
fn sort_pairs(slice: &mut [(u64, u64)]) {
    let n = slice.len();
    if n <= 1 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_pairs(slice, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        slice.swap(0, end);
        sift_down_pairs(slice, 0, end);
    }
}

/// Restore max-heap order downward from `root` in `slice[..end]`.
fn sift_down_pairs(slice: &mut [(u64, u64)], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let right = left + 1;
        let mut largest = root;
        if slice[left].0 > slice[largest].0 {
            largest = left;
        }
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

/// Compute the canonical order-independent 64-bit sector Merkle root over non-ephemeral entities.
/// Ephemeral/local transient IDs are excluded from the persistent lockstep root so they never cause cascades.
pub(super) fn sector_merkle_root<const CAP: usize>(
    sector_id: u32,
    entities: &[PuppetEntityDelta],
    orphan_map: Option<&OrphanRidMap<CAP>>,
) -> Option<u64> {
    if entities.len() > MAX_SECTOR_ENTITIES {
        return None;
    }
    let mut leaves = [(0u64, 0u64); MAX_SECTOR_ENTITIES];
    let mut count = 0usize;
    for d in entities {
        if d.rid == 0 || is_ephemeral_or_local_rid(d.rid) {
            continue;
        }
        let canon_rid = orphan_map.and_then(|m| m.lookup_authority(d.rid)).unwrap_or(d.rid);
        leaves[count] = (canon_rid, entity_leaf_hash(canon_rid, d));
        count += 1;
    }
    sort_pairs(&mut leaves[..count]);
    let mut acc = lockstep::mix(SECTOR_MERKLE_SALT ^ u64::from(sector_id) ^ (count as u64));
    for &(rid, leaf) in &leaves[..count] {
        acc = lockstep::mix(acc ^ rid);
        acc = lockstep::mix(acc ^ leaf);
    }
    Some(acc)
}

/// Run a bounded 2-round per-sector Merkle re-merge reconciliation pass on `local_entities`.
/// Patches drifted entity transforms/velocities/health in place, maps transient orphans, and fails closed on budget/structural overflow.
pub(super) fn reconcile_merge_sector<const CAP: usize, F>(
    sector_id: u32,
    authority_entities: &[PuppetEntityDelta],
    local_entities: &mut [PuppetEntityDelta],
    orphan_map: &mut OrphanRidMap<CAP>,
    mut on_patch: F,
) -> MergeOutcome
where
    F: FnMut(u64, &PuppetEntityDelta) -> bool,
{
    if authority_entities.len() > MAX_SECTOR_ENTITIES || local_entities.len() > MAX_SECTOR_ENTITIES {
        ESCALATED.fetch_add(1, Relaxed);
        return MergeOutcome::EscalateResync { cause: EscalateCause::SectorOverflow, rid: 0 };
    }
    let Some(auth_root) = sector_merkle_root(sector_id, authority_entities, Some(orphan_map)) else {
        ESCALATED.fetch_add(1, Relaxed);
        return MergeOutcome::EscalateResync { cause: EscalateCause::SectorOverflow, rid: 0 };
    };
    let Some(initial_local_root) = sector_merkle_root(sector_id, local_entities, Some(orphan_map)) else {
        ESCALATED.fetch_add(1, Relaxed);
        return MergeOutcome::EscalateResync { cause: EscalateCause::SectorOverflow, rid: 0 };
    };

    // Count & quarantine any transient/local orphans on either side first.
    let mut orphans_mapped = 0u32;
    for d in local_entities.iter() {
        if is_ephemeral_or_local_rid(d.rid) {
            orphans_mapped += 1;
        }
    }
    for d in authority_entities {
        if is_ephemeral_or_local_rid(d.rid) {
            orphans_mapped += 1;
        }
    }

    if auth_root == initial_local_root && orphans_mapped == 0 {
        return MergeOutcome::AlreadyConverged { root: auth_root };
    }

    let mut total_patched = 0u32;
    for round in 1..=MAX_HEAL_ROUNDS {
        // Verify no unmapped structural/persistent entity exists only on the local side.
        for local in local_entities.iter() {
            if local.rid == 0 || is_ephemeral_or_local_rid(local.rid) {
                continue;
            }
            let auth_key = orphan_map.lookup_authority(local.rid).unwrap_or(local.rid);
            let exists_on_auth =
                authority_entities.iter().any(|a| !is_ephemeral_or_local_rid(a.rid) && a.rid == auth_key);
            if !exists_on_auth {
                ESCALATED.fetch_add(1, Relaxed);
                return MergeOutcome::EscalateResync {
                    cause: EscalateCause::StructuralEntityMissing,
                    rid: local.rid,
                };
            }
        }

        // Match every authoritative persistent entity against local state and patch in place.
        for auth in authority_entities {
            if auth.rid == 0 || is_ephemeral_or_local_rid(auth.rid) {
                continue;
            }
            let target_local_rid = orphan_map.lookup_local(auth.rid).unwrap_or(auth.rid);
            let local_slot = local_entities.iter_mut().find(|l| l.rid == target_local_rid);
            let Some(local) = local_slot else {
                ESCALATED.fetch_add(1, Relaxed);
                return MergeOutcome::EscalateResync {
                    cause: EscalateCause::StructuralEntityMissing,
                    rid: auth.rid,
                };
            };
            if target_local_rid != auth.rid {
                orphans_mapped += 1;
            }
            if !state_bit_eq(auth, local) {
                if total_patched as usize >= MAX_HEAL_ENTITIES_PER_MERGE {
                    ESCALATED.fetch_add(1, Relaxed);
                    return MergeOutcome::EscalateResync {
                        cause: EscalateCause::BudgetExceeded,
                        rid: auth.rid,
                    };
                }
                let mut patched_delta = *auth;
                patched_delta.rid = target_local_rid;
                if !on_patch(target_local_rid, &patched_delta) {
                    ESCALATED.fetch_add(1, Relaxed);
                    return MergeOutcome::EscalateResync {
                        cause: EscalateCause::PostHealRootMismatch,
                        rid: auth.rid,
                    };
                }
                *local = patched_delta;
                total_patched += 1;
            }
        }

        // Post-round Merkle verification.
        let post_root = sector_merkle_root(sector_id, local_entities, Some(orphan_map));
        if post_root == Some(auth_root) {
            MERGES_HEALED.fetch_add(1, Relaxed);
            if orphans_mapped != 0 {
                ORPHANS_MAPPED.fetch_add(u64::from(orphans_mapped), Relaxed);
            }
            return MergeOutcome::Converged {
                round,
                patched: total_patched,
                orphans_mapped,
                root: auth_root,
            };
        }
    }

    ESCALATED.fetch_add(1, Relaxed);
    MergeOutcome::EscalateResync { cause: EscalateCause::PostHealRootMismatch, rid: 0 }
}

/// Return cumulative bubble merge sectors healed in place (`brm_merges_healed`).
pub(super) fn merges_healed() -> u64 {
    MERGES_HEALED.load(Relaxed)
}

/// Return cumulative transient/orphan entity IDs mapped during merges (`brm_orphans_mapped`).
pub(super) fn orphans_mapped() -> u64 {
    ORPHANS_MAPPED.load(Relaxed)
}

/// Return cumulative fail-closed escalations to normal resync (`brm_escalated`).
pub(super) fn escalated() -> u64 {
    ESCALATED.load(Relaxed)
}

/// Reset all reconciliation telemetry counters to zero.
pub(super) fn reset_stats() {
    MERGES_HEALED.store(0, Relaxed);
    ORPHANS_MAPPED.store(0, Relaxed);
    ESCALATED.store(0, Relaxed);
}
