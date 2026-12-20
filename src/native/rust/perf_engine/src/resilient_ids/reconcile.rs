//! Layer 3 — Merkle orphan reconciliation and hybrid bidirectional `RidTranslationTable` (`no_std`).
//! Heals ephemeral orphans in-place via `X4MR` with zero reload and decouples client `AutoIDMap` IDs.

use x4::lockstep;

use crate::merkle_resync::{DiffBatch, DiffKind, EntityPatch};
use crate::split_attention::puppet::PuppetEntityDelta;

use super::pools::{
    LANE_TAG_TRANSLATED_LOCAL, PersistenceClass, RidOrigin, TAG_SHIFT, classify_rid, is_lua_exact,
};

/// Maximum reconciliation actions buffered for one sector diff pass.
pub const MAX_RECONCILE_ACTIONS: usize = 128;
/// Maximum entity IDs per side sorted in stack scratch during `reconcile_sector_rids`.
pub const MAX_SECTOR_AUDIT_RIDS: usize = 256;
/// Default power-of-two capacity of `RidTranslationTable` (both forward and reverse hash tables).
pub const DEFAULT_TRANSLATION_CAP: usize = 512;
/// Maximum open-addressing probe window before reporting `TranslationError::TableFull`.
pub const MAX_TRANSLATION_PROBES: usize = 32;

/// Domain salt for hashing `server_rid` keys inside `RidTranslationTable`.
const FWD_HASH_SALT: u64 = 0x5834_5249_4446_5744; // x4_build_table: not an RVA
/// Domain salt for hashing `local_rid` keys inside `RidTranslationTable`.
const REV_HASH_SALT: u64 = 0x5834_5249_4452_4556; // x4_build_table: not an RVA

/// High-level severity class assigned to any diverging `rid` found in a Merkle sector diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrphanClass {
    /// Extra or missing ephemeral entity (bullet, crate, mass-traffic, drone, wreck): heal live.
    EphemeralOrphan,
    /// Persistent mobile entity mismatch (ship, NPC, fleet): remap if translated, else escalate.
    PersistentMismatch,
    /// Structural entity or vanilla `< 2^41` ID divergence: fail closed to full reload.
    StructuralDivergence,
}

/// Specific cause recorded when Layer 3 must escalate a sector mismatch to full reload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscalateReason {
    /// Station, module, gate, or MD-cue structural entity diverged between host and client.
    StructuralEntityMismatch,
    /// Persistent ship/NPC mismatch could not be resolved by an active `RidTranslationTable` link.
    UnmappedPersistentMismatch,
    /// Legacy vanilla `< 2^41` or invalid ID diverged without resilient lane partitioning.
    VanillaIdShift,
    /// Sector entity list or reconciliation action buffer exceeded fixed `#![no_std]` capacity.
    CapacityOverflow,
}

/// One deterministic reconciliation action emitted for a diverging sector entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconcileAction {
    /// Delete an extra client-only ephemeral orphan in place (zero cascade, zero reload).
    DeleteOrphan {
        /// Canonical runtime ID of the client-only orphan.
        rid: u64,
        /// Authoritative sector index.
        sector_id: u16,
        /// Persistence class of the orphan (always `Ephemeral`).
        class: PersistenceClass,
    },
    /// Spawn a host-only ephemeral entity on the client using its exact canonical `rid`.
    SpawnMissingWithExactRid {
        /// Canonical runtime ID to assign to the newly spawned entity.
        rid: u64,
        /// Authoritative sector index.
        sector_id: u16,
        /// Persistence class of the missing entity (always `Ephemeral`).
        class: PersistenceClass,
    },
    /// Reconcile a persistent entity whose canonical `host_rid` maps to `local_rid` via translation.
    RemapPersistent {
        /// Authoritative server/host runtime ID.
        host_rid: u64,
        /// Locally allocated client runtime ID bound to `host_rid`.
        local_rid: u64,
        /// Authoritative sector index.
        sector_id: u16,
    },
    /// Fail-closed escalation requiring full save resync / reload.
    EscalateReload {
        /// Diverging runtime ID that triggered escalation (`0` on buffer overflow).
        rid: u64,
        /// Authoritative sector index.
        sector_id: u16,
        /// Structured reason why in-place repair cannot proceed safely.
        reason: EscalateReason,
    },
}

impl ReconcileAction {
    /// Placeholder zeroed action for fixed-size array initialization.
    const EMPTY: Self =
        Self::EscalateReload { rid: 0, sector_id: 0, reason: EscalateReason::CapacityOverflow };
}

/// Fixed-capacity reconciliation plan produced for one diverging sector.
#[derive(Clone, Copy, Debug)]
pub struct ReconcilePlan<const CAP: usize = MAX_RECONCILE_ACTIONS> {
    /// Deterministic actions emitted in ascending `rid` order (`actions[..len]`).
    actions: [ReconcileAction; CAP],
    /// Number of valid actions stored in `actions`.
    len: usize,
    /// Count of client-only ephemeral orphans scheduled for in-place deletion.
    pub ephemeral_deleted: u32,
    /// Count of host-only ephemeral entities scheduled for exact-RID spawn.
    pub ephemeral_spawned: u32,
    /// Count of persistent mismatches resolved cleanly via `RidTranslationTable`.
    pub persistent_remapped: u32,
    /// Count of structural or unmapped mismatches requiring full reload.
    pub escalated: u32,
    /// Set when input entity slices or `CAP` overflowed (treated as fail-closed escalation).
    pub overflowed: bool,
}

impl<const CAP: usize> ReconcilePlan<CAP> {
    /// Construct an empty reconciliation plan.
    pub const fn new() -> Self {
        Self {
            actions: [ReconcileAction::EMPTY; CAP],
            len: 0,
            ephemeral_deleted: 0,
            ephemeral_spawned: 0,
            persistent_remapped: 0,
            escalated: 0,
            overflowed: false,
        }
    }

    /// Borrow all planned reconciliation actions in canonical order.
    pub fn as_slice(&self) -> &[ReconcileAction] {
        &self.actions[..self.len]
    }

    /// Return `true` when any structural mismatch or overflow requires a full reload.
    pub const fn needs_reload(&self) -> bool {
        self.escalated > 0 || self.overflowed
    }

    /// Return the total count of entities healed live without triggering a full reload.
    pub const fn healed_count(&self) -> u32 {
        self.ephemeral_deleted + self.ephemeral_spawned + self.persistent_remapped
    }

    /// Append one action into `self`, updating summary counters and marking overflow fail-closed.
    fn push(&mut self, action: ReconcileAction) {
        if self.len >= CAP {
            self.overflowed = true;
            self.escalated += 1;
            return;
        }
        match action {
            ReconcileAction::DeleteOrphan { .. } => self.ephemeral_deleted += 1,
            ReconcileAction::SpawnMissingWithExactRid { .. } => self.ephemeral_spawned += 1,
            ReconcileAction::RemapPersistent { .. } => self.persistent_remapped += 1,
            ReconcileAction::EscalateReload { .. } => self.escalated += 1,
        }
        self.actions[self.len] = action;
        self.len += 1;
    }

    /// Emit all planned actions into an `X4MR` `merkle_resync::DiffBatch`; returns `false` if full.
    pub fn push_to_diff_batch<const BCAP: usize>(&self, batch: &mut DiffBatch<BCAP>) -> bool {
        let mut ok = true;
        if self.overflowed {
            ok &= batch.push(DiffKind::StructuralUnrepairable(0));
        }
        for &action in self.as_slice() {
            let record = match action {
                ReconcileAction::DeleteOrphan { rid, .. } => DiffKind::RemoveClientOnly(rid),
                ReconcileAction::SpawnMissingWithExactRid { rid, sector_id, .. } => {
                    DiffKind::Entity(EntityPatch { rid, sector_id, ..EntityPatch::EMPTY })
                }
                ReconcileAction::RemapPersistent { host_rid, sector_id, .. } => {
                    DiffKind::Entity(EntityPatch { rid: host_rid, sector_id, ..EntityPatch::EMPTY })
                }
                ReconcileAction::EscalateReload { rid, .. } => DiffKind::StructuralUnrepairable(rid),
            };
            ok &= batch.push(record);
        }
        ok
    }
}

impl<const CAP: usize> Default for ReconcilePlan<CAP> {
    /// Construct an empty `ReconcilePlan`.
    fn default() -> Self {
        Self::new()
    }
}

/// Classify a diverging runtime ID in O(1) using its 53-bit resilient namespace tag.
pub const fn classify_mismatch(rid: u64) -> OrphanClass {
    match classify_rid(rid) {
        RidOrigin::Pool { class: PersistenceClass::Ephemeral, .. }
        | RidOrigin::CreatorKeyed { class: PersistenceClass::Ephemeral, .. } => OrphanClass::EphemeralOrphan,
        RidOrigin::Pool { class: PersistenceClass::Persistent, .. }
        | RidOrigin::CreatorKeyed { class: PersistenceClass::Persistent, .. }
        | RidOrigin::TranslatedLocal { .. } => OrphanClass::PersistentMismatch,
        RidOrigin::Pool { class: PersistenceClass::Structural, .. }
        | RidOrigin::CreatorKeyed { class: PersistenceClass::Structural, .. }
        | RidOrigin::Vanilla
        | RidOrigin::Invalid => OrphanClass::StructuralDivergence,
    }
}

/// Sort `slice` ascending in-place via iterative heap sort (`no_std`, O(N log N) worst case).
fn sort_u64_asc(slice: &mut [u64]) {
    let n = slice.len();
    if n <= 1 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_u64(slice, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        slice.swap(0, end);
        sift_down_u64(slice, 0, end);
    }
}

/// Restore max-heap order downward from `root` in `slice[..end]`.
fn sift_down_u64(slice: &mut [u64], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let right = left + 1;
        let mut largest = root;
        if slice[left] > slice[largest] {
            largest = left;
        }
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

/// Deduplicate an ascending-sorted `u64` slice in place, returning the unique prefix length.
fn dedup_sorted(slice: &mut [u64]) -> usize {
    if slice.is_empty() {
        return 0;
    }
    let mut write = 1usize;
    for read in 1..slice.len() {
        if slice[read] != slice[write - 1] {
            slice[write] = slice[read];
            write += 1;
        }
    }
    write
}

/// Compare `host_rids` vs `client_rids` for `sector_id` and build a deterministic `ReconcilePlan`.
/// Heals ephemeral orphans in place, honors `translation` links for persistent IDs, and escalates structural splits.
pub fn reconcile_sector_rids<const CAP: usize, const TCAP: usize>(
    sector_id: u16,
    host_rids: &[u64],
    client_rids: &[u64],
    translation: Option<&RidTranslationTable<TCAP>>,
) -> ReconcilePlan<CAP> {
    let mut plan = ReconcilePlan::new();
    if host_rids.len() > MAX_SECTOR_AUDIT_RIDS || client_rids.len() > MAX_SECTOR_AUDIT_RIDS {
        plan.overflowed = true;
        plan.push(ReconcileAction::EscalateReload {
            rid: 0,
            sector_id,
            reason: EscalateReason::CapacityOverflow,
        });
        return plan;
    }

    let mut host_buf = [0u64; MAX_SECTOR_AUDIT_RIDS];
    host_buf[..host_rids.len()].copy_from_slice(host_rids);
    sort_u64_asc(&mut host_buf[..host_rids.len()]);
    let host_len = dedup_sorted(&mut host_buf[..host_rids.len()]);
    let host = &host_buf[..host_len];

    let mut client_buf = [0u64; MAX_SECTOR_AUDIT_RIDS];
    client_buf[..client_rids.len()].copy_from_slice(client_rids);
    sort_u64_asc(&mut client_buf[..client_rids.len()]);
    let client_len = dedup_sorted(&mut client_buf[..client_rids.len()]);
    let client = &client_buf[..client_len];

    let mut hi = 0usize;
    let mut ci = 0usize;
    while hi < host.len() || ci < client.len() {
        if hi < host.len() && ci < client.len() && host[hi] == client[ci] {
            hi += 1;
            ci += 1;
            continue;
        }
        let take_host = hi < host.len() && (ci >= client.len() || host[hi] < client[ci]);
        if take_host {
            let rid = host[hi];
            hi += 1;
            if let Some(tbl) = translation
                && let Some(local_rid) = tbl.server_to_local(rid)
                && client.binary_search(&local_rid).is_ok()
            {
                plan.push(ReconcileAction::RemapPersistent { host_rid: rid, local_rid, sector_id });
                continue;
            }
            match classify_mismatch(rid) {
                OrphanClass::EphemeralOrphan => {
                    plan.push(ReconcileAction::SpawnMissingWithExactRid {
                        rid,
                        sector_id,
                        class: PersistenceClass::Ephemeral,
                    });
                }
                OrphanClass::PersistentMismatch => {
                    plan.push(ReconcileAction::EscalateReload {
                        rid,
                        sector_id,
                        reason: EscalateReason::UnmappedPersistentMismatch,
                    });
                }
                OrphanClass::StructuralDivergence => {
                    let reason = match classify_rid(rid) {
                        RidOrigin::Vanilla | RidOrigin::Invalid => EscalateReason::VanillaIdShift,
                        _ => EscalateReason::StructuralEntityMismatch,
                    };
                    plan.push(ReconcileAction::EscalateReload { rid, sector_id, reason });
                }
            }
        } else {
            let rid = client[ci];
            ci += 1;
            if let Some(tbl) = translation
                && let Some(server_rid) = tbl.local_to_server(rid)
                && host.binary_search(&server_rid).is_ok()
            {
                // Already accounted for via host-side `RemapPersistent`.
                continue;
            }
            match classify_mismatch(rid) {
                OrphanClass::EphemeralOrphan => {
                    plan.push(ReconcileAction::DeleteOrphan {
                        rid,
                        sector_id,
                        class: PersistenceClass::Ephemeral,
                    });
                }
                OrphanClass::PersistentMismatch => {
                    plan.push(ReconcileAction::EscalateReload {
                        rid,
                        sector_id,
                        reason: EscalateReason::UnmappedPersistentMismatch,
                    });
                }
                OrphanClass::StructuralDivergence => {
                    let reason = match classify_rid(rid) {
                        RidOrigin::Vanilla | RidOrigin::Invalid => EscalateReason::VanillaIdShift,
                        _ => EscalateReason::StructuralEntityMismatch,
                    };
                    plan.push(ReconcileAction::EscalateReload { rid, sector_id, reason });
                }
            }
        }
    }
    plan
}

/// Allocate a LuaJIT-exact Layer 3 translated local proxy ID (`tag = 7`, `< 2^53`) from `seq`.
pub const fn pack_translated_local_rid(seq: u64) -> u64 {
    let payload = seq & ((1u64 << TAG_SHIFT) - 1);
    let non_zero = if payload == 0 { 1 } else { payload };
    ((LANE_TAG_TRANSLATED_LOCAL as u64) << TAG_SHIFT) | non_zero
}

/// Fail-closed error returned by `RidTranslationTable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranslationError {
    /// Zero or `>= 2^53` non-Lua-exact runtime ID rejected.
    InvalidRid,
    /// Either `server_rid` or `local_rid` is already bound to a different partner.
    Conflict,
    /// Fixed-capacity open-addressed table reached its probe or load limit.
    TableFull,
}

/// Open-addressed slot occupancy state inside `RidTranslationTable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum MapState {
    /// Never occupied or compacted clean; terminates probe chains.
    Empty = 0,
    /// Actively stores a valid `(key -> val, generation)` mapping.
    Occupied = 1,
    /// Deleted entry preserving probe chains until reuse or compaction.
    Tombstone = 2,
    /// Transient marker used during O(1)-stack in-place tombstone compaction.
    Relocating = 3,
}

/// One open-addressed hash table slot mapping `key -> val` with a generation tag.
#[derive(Clone, Copy, Debug)]
struct MapSlot {
    /// Lookup key (`server_rid` in forward table, `local_rid` in reverse table).
    key: u64,
    /// Mapped partner ID (`local_rid` in forward table, `server_rid` in reverse table).
    val: u64,
    /// Monotonic generation tag issued when this binding was inserted.
    generation: u32,
    /// Slot occupancy state (`Empty`, `Occupied`, `Tombstone`, `Relocating`).
    state: MapState,
}

impl MapSlot {
    /// Empty slot constant for `.bss` initialization.
    const EMPTY: Self = Self { key: 0, val: 0, generation: 0, state: MapState::Empty };
}

/// Fixed-capacity O(1) bidirectional `server_rid <-> local_rid` table with generations and tombstone cleanup.
#[derive(Clone, Copy, Debug)]
pub struct RidTranslationTable<const CAP: usize = DEFAULT_TRANSLATION_CAP> {
    /// Forward open-addressed index (`server_rid -> local_rid`).
    fwd: [MapSlot; CAP],
    /// Reverse open-addressed index (`local_rid -> server_rid`).
    rev: [MapSlot; CAP],
    /// Number of currently live bidirectional bindings.
    live: usize,
    /// Tombstone count in `fwd` (mirrors `rev` tombstones).
    tombstones: usize,
    /// Monotonic generation tag counter incremented on every fresh insert.
    next_gen: u32,
    /// Cumulative automatic or manual compaction passes completed.
    compactions: u32,
}

impl<const CAP: usize> RidTranslationTable<CAP> {
    /// Const-initialize an empty bidirectional translation table in `.bss`.
    pub const fn new() -> Self {
        Self {
            fwd: [MapSlot::EMPTY; CAP],
            rev: [MapSlot::EMPTY; CAP],
            live: 0,
            tombstones: 0,
            next_gen: 1,
            compactions: 0,
        }
    }

    /// Clear every binding, tombstone, and counter back to empty state.
    pub fn clear(&mut self) {
        for slot in &mut self.fwd {
            *slot = MapSlot::EMPTY;
        }
        for slot in &mut self.rev {
            *slot = MapSlot::EMPTY;
        }
        self.live = 0;
        self.tombstones = 0;
        self.next_gen = 1;
        self.compactions = 0;
    }

    /// Return the number of live `server_rid <-> local_rid` bindings.
    pub const fn len(&self) -> usize {
        self.live
    }

    /// Return `true` when no bindings are currently stored.
    pub const fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Return the current number of uncompacted tombstone slots.
    pub const fn tombstones(&self) -> usize {
        self.tombstones
    }

    /// Return the cumulative number of in-place tombstone compactions executed.
    pub const fn compactions(&self) -> u32 {
        self.compactions
    }

    /// Compute the home bucket index in `0..CAP` for `key` under `salt`.
    #[inline]
    fn bucket(key: u64, salt: u64) -> usize {
        (lockstep::mix(salt ^ key) as usize) & (CAP - 1)
    }

    /// Look up `key` inside `table` in O(1), returning `(slot_index, val, generation)` if live.
    fn find_slot(table: &[MapSlot; CAP], key: u64, salt: u64) -> Option<(usize, u64, u32)> {
        let mask = CAP - 1;
        let start = Self::bucket(key, salt);
        for step in 0..MAX_TRANSLATION_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            let slot = table[idx];
            match slot.state {
                MapState::Empty => return None,
                MapState::Occupied if slot.key == key => {
                    return Some((idx, slot.val, slot.generation));
                }
                MapState::Occupied | MapState::Tombstone | MapState::Relocating => {}
            }
        }
        None
    }

    /// Find an insertion index for a new `key` in `table` (reusing the first tombstone if seen).
    fn find_insert_slot(table: &[MapSlot; CAP], key: u64, salt: u64) -> Option<(usize, bool)> {
        let mask = CAP - 1;
        let start = Self::bucket(key, salt);
        let mut first_tomb: Option<usize> = None;
        for step in 0..MAX_TRANSLATION_PROBES.min(CAP) {
            let idx = (start + step) & mask;
            match table[idx].state {
                MapState::Empty => {
                    return Some(match first_tomb {
                        Some(t) => (t, true),
                        None => (idx, false),
                    });
                }
                MapState::Tombstone if first_tomb.is_none() => first_tomb = Some(idx),
                MapState::Occupied | MapState::Tombstone | MapState::Relocating => {}
            }
        }
        first_tomb.map(|t| (t, true))
    }

    /// Look up the local client ID bound to `server_rid` in O(1).
    pub fn server_to_local(&self, server_rid: u64) -> Option<u64> {
        Self::find_slot(&self.fwd, server_rid, FWD_HASH_SALT).map(|(_, val, _)| val)
    }

    /// Look up the authoritative server ID bound to `local_rid` in O(1).
    pub fn local_to_server(&self, local_rid: u64) -> Option<u64> {
        Self::find_slot(&self.rev, local_rid, REV_HASH_SALT).map(|(_, val, _)| val)
    }

    /// Look up `(local_rid, generation)` bound to `server_rid` in O(1).
    pub fn server_entry(&self, server_rid: u64) -> Option<(u64, u32)> {
        Self::find_slot(&self.fwd, server_rid, FWD_HASH_SALT).map(|(_, val, generation)| (val, generation))
    }

    /// Insert a bidirectional `server_rid <-> local_rid` link and return its generation tag.
    pub fn insert(&mut self, server_rid: u64, local_rid: u64) -> Result<u32, TranslationError> {
        if !is_lua_exact(server_rid) || !is_lua_exact(local_rid) {
            return Err(TranslationError::InvalidRid);
        }
        if let Some((_, existing_local, generation)) = Self::find_slot(&self.fwd, server_rid, FWD_HASH_SALT) {
            return if existing_local == local_rid {
                Ok(generation)
            } else {
                Err(TranslationError::Conflict)
            };
        }
        if Self::find_slot(&self.rev, local_rid, REV_HASH_SALT).is_some() {
            return Err(TranslationError::Conflict);
        }
        // Keep load factor <= 75% so O(1) probing never degrades.
        if (self.live + 1) * 4 > CAP * 3 {
            return Err(TranslationError::TableFull);
        }
        if self.tombstones >= (CAP / 4).max(1) {
            self.compact();
        }

        let (fwd_idx, fwd_reused) = match Self::find_insert_slot(&self.fwd, server_rid, FWD_HASH_SALT) {
            Some(pair) => pair,
            None => {
                if self.tombstones > 0 {
                    self.compact();
                    Self::find_insert_slot(&self.fwd, server_rid, FWD_HASH_SALT)
                        .ok_or(TranslationError::TableFull)?
                } else {
                    return Err(TranslationError::TableFull);
                }
            }
        };
        let (rev_idx, _rev_reused) = match Self::find_insert_slot(&self.rev, local_rid, REV_HASH_SALT) {
            Some(pair) => pair,
            None => {
                if self.tombstones > 0 {
                    self.compact();
                    // Re-resolve forward slot after compaction moved entries.
                    let (f2, r2) = Self::find_insert_slot(&self.fwd, server_rid, FWD_HASH_SALT)
                        .ok_or(TranslationError::TableFull)?;
                    let (v2, _) = Self::find_insert_slot(&self.rev, local_rid, REV_HASH_SALT)
                        .ok_or(TranslationError::TableFull)?;
                    return self.commit_insert(f2, r2, v2, server_rid, local_rid);
                }
                return Err(TranslationError::TableFull);
            }
        };
        self.commit_insert(fwd_idx, fwd_reused, rev_idx, server_rid, local_rid)
    }

    /// Write a validated bidirectional binding into `(fwd_idx, rev_idx)` and advance `next_gen`.
    fn commit_insert(
        &mut self,
        fwd_idx: usize,
        fwd_reused: bool,
        rev_idx: usize,
        server_rid: u64,
        local_rid: u64,
    ) -> Result<u32, TranslationError> {
        let generation = self.next_gen;
        self.next_gen = self.next_gen.wrapping_add(1).max(1);
        self.fwd[fwd_idx] =
            MapSlot { key: server_rid, val: local_rid, generation, state: MapState::Occupied };
        self.rev[rev_idx] =
            MapSlot { key: local_rid, val: server_rid, generation, state: MapState::Occupied };
        self.live += 1;
        if fwd_reused && self.tombstones > 0 {
            self.tombstones -= 1;
        }
        Ok(generation)
    }

    /// Remove the bidirectional mapping for `server_rid`, returning its former `local_rid` if present.
    pub fn remove_by_server(&mut self, server_rid: u64) -> Option<u64> {
        let (fwd_idx, local_rid, _) = Self::find_slot(&self.fwd, server_rid, FWD_HASH_SALT)?;
        self.fwd[fwd_idx] = MapSlot { state: MapState::Tombstone, ..MapSlot::EMPTY };
        if let Some((rev_idx, _, _)) = Self::find_slot(&self.rev, local_rid, REV_HASH_SALT) {
            self.rev[rev_idx] = MapSlot { state: MapState::Tombstone, ..MapSlot::EMPTY };
        }
        self.live = self.live.saturating_sub(1);
        self.tombstones += 1;
        if self.tombstones >= (CAP / 4).max(1) {
            self.compact();
        }
        Some(local_rid)
    }

    /// Remove the bidirectional mapping for `local_rid`, returning its former `server_rid` if present.
    pub fn remove_by_local(&mut self, local_rid: u64) -> Option<u64> {
        let (rev_idx, server_rid, _) = Self::find_slot(&self.rev, local_rid, REV_HASH_SALT)?;
        self.rev[rev_idx] = MapSlot { state: MapState::Tombstone, ..MapSlot::EMPTY };
        if let Some((fwd_idx, _, _)) = Self::find_slot(&self.fwd, server_rid, FWD_HASH_SALT) {
            self.fwd[fwd_idx] = MapSlot { state: MapState::Tombstone, ..MapSlot::EMPTY };
        }
        self.live = self.live.saturating_sub(1);
        self.tombstones += 1;
        if self.tombstones >= (CAP / 4).max(1) {
            self.compact();
        }
        Some(server_rid)
    }

    /// Scrub all tombstones from `fwd` and `rev` in place with O(1) extra stack space.
    pub fn compact(&mut self) {
        Self::compact_half(&mut self.fwd, FWD_HASH_SALT);
        Self::compact_half(&mut self.rev, REV_HASH_SALT);
        self.tombstones = 0;
        self.compactions = self.compactions.wrapping_add(1);
    }

    /// Rehash one open-addressed half-table in place, eliminating every `Tombstone`.
    fn compact_half(table: &mut [MapSlot; CAP], salt: u64) {
        let mask = CAP - 1;
        for slot in table.iter_mut() {
            match slot.state {
                MapState::Tombstone => *slot = MapSlot::EMPTY,
                MapState::Occupied => slot.state = MapState::Relocating,
                MapState::Empty | MapState::Relocating => {}
            }
        }
        for i in 0..CAP {
            while table[i].state == MapState::Relocating {
                let mut cur = table[i];
                table[i] = MapSlot::EMPTY;
                cur.state = MapState::Occupied;
                loop {
                    let start = Self::bucket(cur.key, salt);
                    let mut placed = false;
                    for step in 0..CAP {
                        let idx = (start + step) & mask;
                        match table[idx].state {
                            MapState::Empty => {
                                table[idx] = cur;
                                placed = true;
                                break;
                            }
                            MapState::Relocating => {
                                core::mem::swap(&mut table[idx], &mut cur);
                                cur.state = MapState::Occupied;
                                break;
                            }
                            MapState::Occupied | MapState::Tombstone => {}
                        }
                    }
                    if placed {
                        break;
                    }
                }
            }
        }
    }

    /// Rewrite a distant-bubble `PuppetEntityDelta`'s `rid` from canonical `server_rid` to `local_rid`.
    pub fn translate_puppet_to_local(&self, mut delta: PuppetEntityDelta) -> Option<PuppetEntityDelta> {
        delta.rid = self.server_to_local(delta.rid)?;
        Some(delta)
    }

    /// Rewrite a local `PuppetEntityDelta`'s `rid` from `local_rid` back to canonical `server_rid`.
    pub fn translate_puppet_to_server(&self, mut delta: PuppetEntityDelta) -> Option<PuppetEntityDelta> {
        delta.rid = self.local_to_server(delta.rid)?;
        Some(delta)
    }
}

impl<const CAP: usize> Default for RidTranslationTable<CAP> {
    /// Construct an empty `RidTranslationTable`.
    fn default() -> Self {
        Self::new()
    }
}
