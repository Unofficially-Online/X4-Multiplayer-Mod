//! 3-Layer Cascade-Proof Runtime ID Architecture (`X4MP_RESILIENT_IDS`).
//! Switch `X4MP_RESILIENT_IDS`: `0` = off (default), `1` = shadow-verify, `2` = active partitioned/creator IDs.

pub mod creator_hash;
pub mod pools;
pub mod reconcile;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

pub use creator_hash::{
    CREATOR_PAYLOAD_BITS, CREATOR_PAYLOAD_MASK, CreatorAssign, CreatorHashError, CreatorSeqRing,
    DEFAULT_SEQ_RING_CAP, MAX_PROBE_STEPS, assign_creator_id, assign_creator_id_in_lane,
    hash_creator_payload, pack_creator_rid, probe_candidate,
};
pub use pools::{
    CATEGORY_MASK, CATEGORY_SHIFT, DEFAULT_POOL_LANES, EntityCategory, LANE_TAG_CREATOR_EPHEMERAL,
    LANE_TAG_CREATOR_PERSISTENT, LANE_TAG_CREATOR_STRUCTURAL, LANE_TAG_EPHEMERAL, LANE_TAG_PERSISTENT,
    LANE_TAG_STRUCTURAL, LANE_TAG_TRANSLATED_LOCAL, LANE_TAG_VANILLA, LUA_EXACT_ID_LIMIT, LaneKey,
    MAX_OWNER_SLOT, OWNER_MASK, OWNER_SHIFT, PartitionedPoolTable, PersistenceClass, PoolError, RidOrigin,
    SECTOR_MASK, SECTOR_SHIFT, SEQ_MASK, TAG_MASK, TAG_SHIFT, VANILLA_ID_LIMIT, classify_rid, is_lua_exact,
    pack_pool_rid,
};
pub use reconcile::{
    DEFAULT_TRANSLATION_CAP, EscalateReason, MAX_RECONCILE_ACTIONS, MAX_SECTOR_AUDIT_RIDS,
    MAX_TRANSLATION_PROBES, OrphanClass, ReconcileAction, ReconcilePlan, RidTranslationTable,
    TranslationError, classify_mismatch, pack_translated_local_rid, reconcile_sector_rids,
};

/// Environment variable controlling resilient IDs (`0` off default, `1` shadow-verify, `2` active).
pub const SWITCH: &CStr = c"X4MP_RESILIENT_IDS";
/// Mode `0`: disabled; classic vanilla X4 `AutoIDMap` shared free-list behavior (default).
pub const MODE_OFF: u8 = 0;
/// Mode `1`: shadow-verify partitioned and creator-keyed IDs alongside X4's `AutoIDMap`.
pub const MODE_SHADOW: u8 = 1;
/// Mode `2`: active cascade-proof partitioned, creator-keyed, and translated runtime IDs.
pub const MODE_ACTIVE: u8 = 2;

/// Sentinel stored in `State::mode_raw` before `X4MP_RESILIENT_IDS` is read from the environment.
const UNREAD: u8 = u8::MAX;

/// Static `.bss` runtime state for `resilient_ids` (`no_std`, zero heap allocation).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_RESILIENT_IDS` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Layer 1 fixed-capacity partitioned pool allocator table.
    pools: Cell<[PartitionedPoolTable<DEFAULT_POOL_LANES>; 1]>,
    /// Layer 2 fixed-capacity per-creator sequence ring.
    seq_ring: Cell<[CreatorSeqRing<DEFAULT_SEQ_RING_CAP>; 1]>,
    /// Layer 3 fixed-capacity bidirectional `server_rid <-> local_rid` translation table.
    translations: Cell<[RidTranslationTable<DEFAULT_TRANSLATION_CAP>; 1]>,
    /// Cumulative ephemeral resilient IDs issued (`rid_ephem`).
    ephem: AtomicU64,
    /// Cumulative persistent and structural resilient IDs issued (`rid_persist`).
    persist: AtomicU64,
    /// Cumulative Layer 2 creator-keyed deterministic IDs issued (`rid_creator`).
    creator: AtomicU64,
    /// Cumulative collision linear-probe hops across creator-keyed assignments (`rid_probes`).
    probes: AtomicU64,
    /// Cumulative Layer 3 orphan/mismatch entities healed in place without reload (`rid_healed`).
    healed: AtomicU64,
    /// Cumulative Layer 3 structural/unmapped escalations requiring full reload (`rid_escalated`).
    escalated: AtomicU64,
}

impl State {
    /// Const-initialize zeroed runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            pools: Cell::new([PartitionedPoolTable::new()]),
            seq_ring: Cell::new([CreatorSeqRing::new()]),
            translations: Cell::new([RidTranslationTable::new()]),
            ephem: AtomicU64::new(0),
            persist: AtomicU64::new(0),
            creator: AtomicU64::new(0),
            probes: AtomicU64::new(0),
            healed: AtomicU64::new(0),
            escalated: AtomicU64::new(0),
        }
    }
}

/// Process-wide static resilient-ID runtime state.
static STATE: State = State::new();

/// Parse `X4MP_RESILIENT_IDS` from byte length `len` and leading byte `first` (`0..=2`, default `0`).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_ACTIVE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_RESILIENT_IDS` mode (`0` off default, `1` shadow-verify, `2` active).
pub fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = super::switches::setting(SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_RESILIENT_IDS` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Allocate one Layer 1 partitioned ID and update `rid_ephem` or `rid_persist` telemetry.
pub fn alloc_pooled(sector_slot: u8, owner_slot: u8, category: EntityCategory) -> Result<u64, PoolError> {
    let rid = STATE.pools.with_mut(|p| p[0].alloc(sector_slot, owner_slot, category))?;
    if category.persistence_class().is_ephemeral() {
        STATE.ephem.fetch_add(1, Relaxed);
    } else {
        STATE.persist.fetch_add(1, Relaxed);
    }
    Ok(rid)
}

/// Shadow-allocate a Layer 1 ID alongside a vanilla `AutoIDMap` ID when `mode() == MODE_SHADOW`.
pub fn shadow_record_vanilla(
    vanilla_rid: u64,
    sector_slot: u8,
    owner_slot: u8,
    category: EntityCategory,
) -> Option<u64> {
    if mode() == MODE_OFF || !is_lua_exact(vanilla_rid) {
        return None;
    }
    let shadow_rid = alloc_pooled(sector_slot, owner_slot, category).ok()?;
    let _ = STATE.translations.with_mut(|t| t[0].insert(shadow_rid, vanilla_rid));
    Some(shadow_rid)
}

/// Allocate one Layer 2 creator-keyed ID using the runtime sequence ring and update `rid_*` telemetry.
pub fn alloc_creator<F>(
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
    let assigned = STATE
        .seq_ring
        .with_mut(|ring| ring[0].assign_next(class, sector_slot, tick, creator_rid, class_id, is_occupied))?;
    STATE.creator.fetch_add(1, Relaxed);
    if class.is_ephemeral() {
        STATE.ephem.fetch_add(1, Relaxed);
    } else {
        STATE.persist.fetch_add(1, Relaxed);
    }
    if assigned.probes != 0 {
        STATE.probes.fetch_add(u64::from(assigned.probes), Relaxed);
    }
    Ok(assigned)
}

/// Reconcile `host_rids` vs `client_rids` for `sector_id` using the runtime translation table.
pub fn reconcile_sector(
    sector_id: u16,
    host_rids: &[u64],
    client_rids: &[u64],
) -> ReconcilePlan<MAX_RECONCILE_ACTIONS> {
    let plan = STATE.translations.with_mut(|tbl| {
        reconcile_sector_rids::<MAX_RECONCILE_ACTIONS, DEFAULT_TRANSLATION_CAP>(
            sector_id,
            host_rids,
            client_rids,
            Some(&tbl[0]),
        )
    });
    let healed = plan.healed_count();
    if healed != 0 {
        STATE.healed.fetch_add(u64::from(healed), Relaxed);
    }
    if plan.escalated != 0 {
        STATE.escalated.fetch_add(u64::from(plan.escalated), Relaxed);
    }
    plan
}

/// Register a bidirectional `server_rid <-> local_rid` binding in the runtime translation table.
pub fn register_translation(server_rid: u64, local_rid: u64) -> Result<u32, TranslationError> {
    STATE.translations.with_mut(|tbl| tbl[0].insert(server_rid, local_rid))
}

/// Look up the local client runtime ID bound to `server_rid` in the runtime translation table.
pub fn translate_to_local(server_rid: u64) -> Option<u64> {
    STATE.translations.with_mut(|tbl| tbl[0].server_to_local(server_rid))
}

/// Look up the canonical server runtime ID bound to `local_rid` in the runtime translation table.
pub fn translate_to_server(local_rid: u64) -> Option<u64> {
    STATE.translations.with_mut(|tbl| tbl[0].local_to_server(local_rid))
}

/// Evict the runtime translation binding for `server_rid`, returning its former `local_rid`.
pub fn remove_translation_by_server(server_rid: u64) -> Option<u64> {
    STATE.translations.with_mut(|tbl| tbl[0].remove_by_server(server_rid))
}

/// Reset all 3 layers' runtime tables, telemetry counters, and mode at gate stop; always returns `true`.
pub fn restore() -> bool {
    STATE.pools.with_mut(|p| p[0].reset());
    STATE.seq_ring.with_mut(|r| r[0].reset());
    STATE.translations.with_mut(|t| t[0].clear());
    STATE.ephem.store(0, Relaxed);
    STATE.persist.store(0, Relaxed);
    STATE.creator.store(0, Relaxed);
    STATE.probes.store(0, Relaxed);
    STATE.healed.store(0, Relaxed);
    STATE.escalated.store(0, Relaxed);
    STATE.mode_raw.store(MODE_OFF, Release);
    true
}

/// Append compact `rid_*` telemetry fields to a status row once `X4MP_RESILIENT_IDS` has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("rid_mode", u32::from(m));
    row.u64("rid_ephem", STATE.ephem.load(Relaxed));
    row.u64("rid_persist", STATE.persist.load(Relaxed));
    row.u64("rid_creator", STATE.creator.load(Relaxed));
    row.u64("rid_probes", STATE.probes.load(Relaxed));
    row.u64("rid_healed", STATE.healed.load(Relaxed));
    row.u64("rid_escalated", STATE.escalated.load(Relaxed));
}
