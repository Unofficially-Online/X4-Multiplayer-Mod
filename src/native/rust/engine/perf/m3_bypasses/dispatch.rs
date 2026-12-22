//! Mode 1 (shadow-verify) and Mode 2 (cached/fast-path) dispatch for Wave-3 battle & station detours.
//! All X4 memory reads use guarded `Address::read`; cache access is restricted to the simulation frame
//! thread outside presentation/UI/faction scopes, and any edge case or verify diff fails closed to X4.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, gate, tls};

use crate::determinism::attention::view_points::c_api as view_c_api;
use crate::presentation::ui::menus::player_settings::c_api as pss_c_api;

use super::cache::{CACHE, CacheKey, KIND_HAS_LICENCE, KIND_ZONE_CONTAINS, PTR_HIGH_MASK, splitmix64};
use super::sites::{
    self, HasLicenceFn, IDX_HAS_LICENCE, IDX_TURRET_UPDATE_MODE, IDX_VALUE_LESS, IDX_ZONE_CONTAINS, SITES,
    TurretUpdateFn, ValueLessFn, ZoneContainsFn,
};

/// `Component::runtime_id` (`u64`, audited in `component.facts`).
const OFF_RUNTIME_ID: usize = 0x08;
/// `Component::parent` pointer (`u64`, audited in `component.facts`).
const OFF_PARENT: usize = 0x70;
/// `Component::parent_connection` pointer (`u64`, audited in `inventory/component.facts`).
const OFF_PARENT_CONNECTION: usize = 0x78;
/// `Component::in_universe` flag (`u8`, audited in `component.facts`).
const OFF_IN_UNIVERSE: usize = 0xd1;
/// `Component::lifecycle` byte (`u8`, `0` = alive, audited in `inventory/component.facts`).
const OFF_LIFECYCLE: usize = 0xd3;
/// `Positional` live local transform block (`[u64; 8]` = 64 bytes at `+0x150`).
const OFF_LOCAL_TRANSFORM: usize = 0x150;
/// `Positional::movement_controller` pointer (`u64`, audited in `inventory/component.facts`).
const OFF_MOVEMENT_CTRL: usize = 0x200;
/// `Zone` embedded bounds shape header (`[u64; 6]` = 48 bytes at `+0x400`).
const OFF_ZONE_BOUNDS: usize = 0x400;

/// `FactionClass::data` pointer (`u64`, `economy.facts`).
const OFF_FACTION_DATA: usize = 0x280;
/// `FactionClass` issuer licence map RB-tree root pointer (`+0x240 + 0x08`).
const OFF_ISSUER_LICENCE_ROOT: usize = 0x248;
/// `FactionClass` issuer licence map RB-tree count (`+0x240 + 0x28`).
const OFF_ISSUER_LICENCE_SIZE: usize = 0x268;
/// `FactionData` held licence map RB-tree root pointer (`+0x2a0 + 0x08`).
const OFF_HOLDER_LICENCE_ROOT: usize = 0x2a8;
/// `FactionData` held licence map RB-tree count (`+0x2a0 + 0x28`).
const OFF_HOLDER_LICENCE_SIZE: usize = 0x2c8;
/// RB-tree node left child pointer offset (`+0x08`).
const OFF_RB_LEFT: usize = 0x08;
/// RB-tree node right child pointer offset (`+0x10`).
const OFF_RB_RIGHT: usize = 0x10;
/// RB-tree node `i32` licence-type key offset (`+0x20`).
const OFF_RB_KEY: usize = 0x20;
/// RB-tree node `small_vector` value header offset (`[u64; 4]` at `+0x28`: data/inline, cap, count).
const OFF_RB_SMALL_VEC: usize = 0x28;
/// Inline capacity sentinel of X4's licence `small_vector` (`cap == 2` means inline elements).
const LICENCE_SMALL_VEC_INLINE_CAP: u64 = 2;
/// Maximum RB-tree hops allowed when fingerprinting a faction's licence tree entry.
const MAX_LICENCE_TREE_HOPS: usize = 16;
/// Maximum heap-backed `small_vector` element count hashed in `HasLicence` (larger fails closed).
const MAX_LICENCE_VEC_ELEMS: u64 = 64;

/// `Turret` weapon mode word (`u32`, read at `UpdateWeaponMode +0x92`).
const OFF_TURRET_MODE: usize = 0x308;
/// `Weapon::is_firing` flag (`u8`, verified in `inventory/physics.facts`).
const OFF_TURRET_IS_FIRING: usize = 0x30d;
/// `Weapon::shoot_controller` pointer (`u64`, verified in `inventory/physics.facts`).
const OFF_TURRET_SHOOT_CTRL: usize = 0x318;
/// `Turret` next weapon-mode evaluation deadline (`f64`, checked at `UpdateWeaponMode +0x47`).
const OFF_TURRET_NEXT_TIME: usize = 0x360;

/// X4 thread-state initialized flag (`u8`, checked before reading TLS game time).
const OFF_TLS_TIME_READY: usize = 0x10;
/// X4 thread-state current game time (`f64`, audited `thread_state::GAME_TIME`).
const OFF_TLS_GAME_TIME: usize = 0x300;
/// Maximum numeric tag handled by `Scripts::Value::Less` inline numeric comparisons (`0..=9`).
const MAX_NUMERIC_VALUE_TAG: u32 = 9;

/// Total intercepted calls per site (`zone`, `licence`, `turret`, `value_less`).
static CALLS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total verified fast-path or cache hits per site (served in Mode 2, checked in Mode 1).
static HITS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total cache misses populated from X4 across cached query sites.
static MISSES: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total X4 invocations saved directly in Mode 2 across all sites.
static SAVED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total Mode 1 shadow-verify comparisons executed across all sites.
static VERIFY_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Total Mode 1 shadow-verify disagreements recorded across all sites.
static VERIFY_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Per-site Mode 1 shadow-verify disagreements.
static SITE_DIFFS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];

/// Execution-context snapshot gating all deterministic simulation cache reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SimCacheGates {
    /// Lockstep session is active (`gate::active()`).
    pub(super) active: bool,
    /// Boot phase has reached admitted simulation ticks (`gate::boot_phase() == 3`).
    pub(super) boot_phase: i32,
    /// Caller runs on the simulation frame thread (`gate::on_frame_thread()`).
    pub(super) on_frame: bool,
    /// `pilot_present` presentation scope is open (`pres_open != 0`).
    pub(super) pres_open: bool,
    /// `faction_present` presentation scope is open (`fpres_open != 0`).
    pub(super) fpres_open: bool,
    /// UI Move bracket is active (`uirep_ui_depth != 0`).
    pub(super) ui_move: bool,
    /// UI replay dispatch bracket is active (`uirep_dispatch_depth != 0`).
    pub(super) dispatch: bool,
    /// Per-slot render scope is active (`render_rng_in_slot != 0`).
    pub(super) render_slot: bool,
    /// Diagnostic probe frame bracket is active (`rid_probe_frame != 0`).
    pub(super) probe: bool,
    /// UI trade faction scope is open (`uitrade_scope_open != 0`).
    pub(super) trade_scope: bool,
    /// UI faction menu view scope is open (`uifac_view_open != 0`).
    pub(super) faction_view: bool,
}

/// Evaluate whether `gates` permit reading or writing the simulation query cache.
#[inline]
pub(super) const fn sim_cache_gates_ok(gates: SimCacheGates) -> bool {
    gates.active
        && gates.boot_phase == 3
        && gates.on_frame
        && !gates.pres_open
        && !gates.fpres_open
        && !gates.ui_move
        && !gates.dispatch
        && !gates.render_slot
        && !gates.probe
        && !gates.trade_scope
        && !gates.faction_view
}

/// Return `true` only on the simulation frame thread during an admitted tick outside presentation/UI scopes.
#[inline]
fn sim_cache_allowed() -> bool {
    sim_cache_gates_ok(SimCacheGates {
        active: gate::active(),
        boot_phase: gate::boot_phase(),
        on_frame: gate::on_frame_thread(),
        pres_open: view_c_api::presentation_open() != 0,
        fpres_open: pss_c_api::faction_presentation_open() != 0,
        ui_move: view_c_api::ui_move_depth() != 0,
        dispatch: view_c_api::dispatch_depth() != 0,
        render_slot: view_c_api::render_in_slot() != 0,
        probe: view_c_api::probe_frame() != 0,
        trade_scope: pss_c_api::trade_scope_open() != 0,
        faction_view: pss_c_api::faction_view_open() != 0,
    })
}

/// Live `U::Turret` fields captured safely before/after `TurretManager::UpdateWeaponMode`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TurretSnap {
    /// Authoritative `Component::runtime_id` (`+0x08`).
    pub(super) runtime_id: u64,
    /// Current turret weapon mode (`+0x308`).
    pub(super) weapon_mode: u32,
    /// Shot-in-progress flag (`+0x30d`).
    pub(super) is_firing: u8,
    /// Active shoot controller pointer (`+0x318`).
    pub(super) shoot_controller: u64,
    /// Next mode-evaluation deadline (`+0x360`).
    pub(super) next_update_time: f64,
}

/// Guarded inline snapshot of one `Scripts::Value` header (`tag` at `+0x00`, `payload` at `+0x08`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ScriptValSnap {
    /// Discriminant tag (`0..=9` cover integer, float, and double numeric values).
    pub(super) tag: u32,
    /// Raw 64-bit inline payload word (`i32`, `i64`, `f32` bits, or `f64` bits).
    pub(super) payload: u64,
}

/// Read the calling thread's `(time_ready, game_time)` safely from X4's TLS block.
fn read_tls_game_time() -> Option<(u8, f64)> {
    let block = tls::x4_block();
    if block.is_null() {
        return None;
    }
    let ready = block.offset(OFF_TLS_TIME_READY).read::<u8>()?;
    let now = block.offset(OFF_TLS_GAME_TIME).read::<f64>()?;
    Some((ready, now))
}

/// Hash a slice of 64-bit state words into a 64-bit fingerprint using SplitMix64 rounds.
#[inline]
pub(super) fn hash_state_words(seed: u64, words: &[u64]) -> u64 {
    let mut h = splitmix64(seed);
    for &w in words {
        h = splitmix64(h ^ w.rotate_left(17));
    }
    h
}

/// Read a stationary alive zone's live hierarchy, transform, and bounds fingerprint; `None` if moving/invalid.
fn read_zone_state_hash(zone: usize) -> Option<u64> {
    if zone == 0 {
        return None;
    }
    let base = Address::new(zone);
    let runtime_id = base.offset(OFF_RUNTIME_ID).read::<u64>()?;
    let parent = base.offset(OFF_PARENT).read::<u64>()?;
    let parent_conn = base.offset(OFF_PARENT_CONNECTION).read::<u64>()?;
    let in_universe = base.offset(OFF_IN_UNIVERSE).read::<u8>()?;
    let lifecycle = base.offset(OFF_LIFECYCLE).read::<u8>()?;
    let movement_ctrl = base.offset(OFF_MOVEMENT_CTRL).read::<u64>()?;
    // Fail closed for any unattached, dying, or dynamically controlled zone.
    if runtime_id == 0 || parent == 0 || in_universe == 0 || lifecycle != 0 || movement_ctrl != 0 {
        return None;
    }
    // Fail closed if the parent space is unattached, dying, or dynamically controlled.
    let parent_base = Address::new(parent as usize);
    let parent_parent = parent_base.offset(OFF_PARENT).read::<u64>()?;
    let parent_in_univ = parent_base.offset(OFF_IN_UNIVERSE).read::<u8>()?;
    let parent_life = parent_base.offset(OFF_LIFECYCLE).read::<u8>()?;
    let parent_mov = parent_base.offset(OFF_MOVEMENT_CTRL).read::<u64>()?;
    if parent_in_univ == 0 || parent_life != 0 || parent_mov != 0 {
        return None;
    }
    let xform = base.offset(OFF_LOCAL_TRANSFORM).read::<[u64; 8]>()?;
    let parent_xform = parent_base.offset(OFF_LOCAL_TRANSFORM).read::<[u64; 8]>()?;
    let bounds = base.offset(OFF_ZONE_BOUNDS).read::<[u64; 6]>()?;
    let h = hash_state_words(runtime_id ^ parent.rotate_left(11), &[parent_conn, parent_parent]);
    let h = hash_state_words(h, &xform);
    let h = hash_state_words(h, &parent_xform);
    Some(hash_state_words(h, &bounds))
}

/// Read a guarded `TurretSnap` from X4 turret pointer `turret`.
fn read_turret_snap(turret: usize) -> Option<TurretSnap> {
    if turret == 0 {
        return None;
    }
    let base = Address::new(turret);
    Some(TurretSnap {
        runtime_id: base.offset(OFF_RUNTIME_ID).read::<u64>()?,
        weapon_mode: base.offset(OFF_TURRET_MODE).read::<u32>()?,
        is_firing: base.offset(OFF_TURRET_IS_FIRING).read::<u8>()?,
        shoot_controller: base.offset(OFF_TURRET_SHOOT_CTRL).read::<u64>()?,
        next_update_time: base.offset(OFF_TURRET_NEXT_TIME).read::<f64>()?,
    })
}

/// Read a guarded `ScriptValSnap` from X4 `Scripts::Value` pointer `ptr` in one 16-byte read.
#[inline]
fn read_script_val(ptr: usize) -> Option<ScriptValSnap> {
    if ptr == 0 {
        return None;
    }
    let words = Address::new(ptr).read::<[u64; 2]>()?;
    Some(ScriptValSnap { tag: words[0] as u32, payload: words[1] })
}

/// Build an exact deterministic `CacheKey` for `U::Zone::ContainsPosition`, or `None` to fail closed.
#[inline]
pub(super) fn zone_contains_key(
    zone: usize,
    pos_bits: [u32; 3],
    time_ready: u8,
    game_time: f64,
    zone_state_hash: u64,
) -> Option<CacheKey> {
    let z = zone as u64;
    if z == 0
        || (z & PTR_HIGH_MASK) != 0
        || time_ready == 0
        || !game_time.is_finite()
        || game_time <= 0.0
        || !f32::from_bits(pos_bits[0]).is_finite()
        || !f32::from_bits(pos_bits[1]).is_finite()
        || !f32::from_bits(pos_bits[2]).is_finite()
    {
        return None;
    }
    let k1 = (u64::from(pos_bits[0]) << 32) | u64::from(pos_bits[1]);
    let k2 = u64::from(pos_bits[2]);
    Some(CacheKey::new(KIND_ZONE_CONTAINS, z, k1, k2, game_time.to_bits(), zone_state_hash))
}

/// Return `Some(1)` when `U::FactionClass::HasLicence` takes X4's exact pure early-out.
#[inline]
pub(super) fn has_licence_early_out(holder: usize, licence_type: u32, issuer: usize) -> Option<u8> {
    if licence_type == 0 || issuer == 0 || holder == issuer { Some(1) } else { None }
}

/// Build an exact `CacheKey` for `HasLicence` combining tree roots/sizes and target-node vector hash.
#[inline]
pub(super) fn has_licence_key(
    holder: usize,
    licence_type: u32,
    issuer: usize,
    tree_struct_hash: u64,
    node_vec_hash: u64,
) -> Option<CacheKey> {
    let h = holder as u64;
    let isr = issuer as u64;
    if h == 0 || isr == 0 || licence_type == 0 || (h & PTR_HIGH_MASK) != 0 || (isr & PTR_HIGH_MASK) != 0 {
        return None;
    }
    Some(CacheKey::new(KIND_HAS_LICENCE, h, isr, u64::from(licence_type), tree_struct_hash, node_vec_hash))
}

/// Walk an X4 `i32`-keyed RB-tree for exact key `licence_type`; returns `Some(0)` if absent, `None` on fault.
fn find_licence_rb_node(root: u64, licence_type: u32) -> Option<u64> {
    let target = licence_type as i32;
    let mut cur = root;
    let mut best = 0u64;
    let mut hops = 0usize;
    while cur != 0 {
        if hops >= MAX_LICENCE_TREE_HOPS {
            return None;
        }
        hops += 1;
        let node = Address::new(cur as usize);
        let key = node.offset(OFF_RB_KEY).read::<i32>()?;
        if key < target {
            cur = node.offset(OFF_RB_RIGHT).read::<u64>()?;
        } else {
            best = cur;
            cur = node.offset(OFF_RB_LEFT).read::<u64>()?;
        }
    }
    if best == 0 {
        return Some(0);
    }
    let best_node = Address::new(best as usize);
    if best_node.offset(OFF_RB_KEY).read::<i32>()? == target { Some(best) } else { Some(0) }
}

/// Hash `holder`'s held-licence `small_vector` entry for `licence_type` (`0` when absent).
fn read_holder_licence_node_hash(root: u64, licence_type: u32) -> Option<u64> {
    let best = find_licence_rb_node(root, licence_type)?;
    if best == 0 {
        return Some(0);
    }
    let vec_hdr = Address::new(best as usize).offset(OFF_RB_SMALL_VEC).read::<[u64; 4]>()?;
    let mut h = hash_state_words(best, &vec_hdr);
    let cap = vec_hdr[2];
    let count = vec_hdr[3];
    // For heap-backed vectors (`cap != 2`), hash every element to catch any in-place mutation.
    if cap != LICENCE_SMALL_VEC_INLINE_CAP && count > 0 {
        let data_ptr = vec_hdr[0];
        if data_ptr == 0 || count > MAX_LICENCE_VEC_ELEMS {
            return None;
        }
        let data = Address::new(data_ptr as usize);
        for i in 0..(count as usize) {
            let elem = data.offset(i * 8).read::<u64>()?;
            h = splitmix64(h ^ elem.rotate_left(17));
        }
    }
    Some(h)
}

/// Read guarded `(tree_struct_hash, node_vec_hash)` fingerprints for both factions in `HasLicence`.
fn read_licence_tree_fingerprint(holder: usize, licence_type: u32, issuer: usize) -> Option<(u64, u64)> {
    let holder_data = Address::new(holder).offset(OFF_FACTION_DATA).read::<u64>()?;
    if holder_data == 0 {
        return None;
    }
    let hd = Address::new(holder_data as usize);
    let holder_root = hd.offset(OFF_HOLDER_LICENCE_ROOT).read::<u64>()?;
    let holder_size = hd.offset(OFF_HOLDER_LICENCE_SIZE).read::<u64>()?;
    let isr = Address::new(issuer);
    let issuer_root = isr.offset(OFF_ISSUER_LICENCE_ROOT).read::<u64>()?;
    let issuer_size = isr.offset(OFF_ISSUER_LICENCE_SIZE).read::<u64>()?;
    let issuer_node = find_licence_rb_node(issuer_root, licence_type)?;
    let tree_struct_hash =
        hash_state_words(holder_root, &[holder_size, issuer_root, issuer_size, issuer_node]);
    let node_vec_hash = read_holder_licence_node_hash(holder_root, licence_type)?;
    Some((tree_struct_hash, node_vec_hash))
}

/// Return `true` when `TurretManager::UpdateWeaponMode` takes X4's exact pure early-out (`next > now`).
#[inline]
pub(super) fn turret_bypass_eligible(
    manager: usize,
    snap: &TurretSnap,
    time_ready: u8,
    game_time: f64,
) -> bool {
    manager != 0
        && snap.runtime_id != 0
        && time_ready != 0
        && game_time.is_finite()
        && game_time > 0.0
        && snap.next_update_time.is_finite()
        && snap.next_update_time > game_time
}

/// Verify bit-exact equality of all tracked `TurretSnap` fields before and after `original`.
#[inline]
pub(super) fn turret_verify_unchanged(before: &TurretSnap, after: &TurretSnap) -> bool {
    before.runtime_id == after.runtime_id
        && before.weapon_mode == after.weapon_mode
        && before.is_firing == after.is_firing
        && before.shoot_controller == after.shoot_controller
        && before.next_update_time.to_bits() == after.next_update_time.to_bits()
}

/// Convert a numeric `Scripts::Value` (`tag <= 9`) to `f64`, matching X4's `0x325610` conversion table.
#[inline]
fn script_val_to_f64(v: ScriptValSnap) -> f64 {
    match v.tag {
        0 | 1 => f64::from(v.payload as u32 as i32),
        2 | 3 => (v.payload as i64) as f64,
        4..=6 => f64::from(f32::from_bits(v.payload as u32)),
        _ => f64::from_bits(v.payload),
    }
}

/// Convert an integer-family `Scripts::Value` (`tag` in `1..=3`) to `i64`, matching X4's `0x325580`.
#[inline]
fn script_val_to_i64(v: ScriptValSnap) -> i64 {
    if v.tag == 1 { i64::from(v.payload as u32 as i32) } else { v.payload as i64 }
}

/// Compute X4's exact numeric `Scripts::Value::Less` for tags `0..=9`, returning `None` for non-numeric tags.
#[inline]
pub(super) fn value_less_fast(lhs: ScriptValSnap, rhs: ScriptValSnap) -> Option<u8> {
    if lhs.tag > MAX_NUMERIC_VALUE_TAG || rhs.tag > MAX_NUMERIC_VALUE_TAG {
        return None;
    }
    let lhs_int = matches!(lhs.tag, 1..=3);
    let rhs_int = matches!(rhs.tag, 1..=3);
    if lhs_int && rhs_int {
        return Some(u8::from(script_val_to_i64(lhs) < script_val_to_i64(rhs)));
    }
    let lf = script_val_to_f64(lhs);
    let rf = script_val_to_f64(rhs);
    // Exact IEEE-754 `comisd rf, lf; seta al` semantics: `rf > lf` (always `0` when either operand is NaN).
    Some(u8::from(rf > lf))
}

/// Record one Mode 1 shadow-verify comparison for site `i`.
pub(super) fn record_verify(i: usize, matched: bool) {
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    if !matched {
        VERIFY_DIFFS.fetch_add(1, Relaxed);
        if let Some(slot) = SITE_DIFFS.get(i) {
            slot.fetch_add(1, Relaxed);
        }
    }
}

/// Return `true` when Mode 2 active serving is permitted (no prior verify divergence observed).
#[inline]
fn active_allowed() -> bool {
    VERIFY_DIFFS.load(Relaxed) == 0
}

/// Hook entry for `U::Zone::ContainsPosition` (`0x83b710` / `0x83b830`).
extern "C" fn zone_contains_hook(zone: usize, pos_ptr: usize) -> u8 {
    let mode = super::search_mode_now();
    if mode == 0 || !sim_cache_allowed() {
        return sites::original_zone_contains()(zone, pos_ptr);
    }
    CALLS[IDX_ZONE_CONTAINS].fetch_add(1, Relaxed);
    let tick = gate::tick();
    let Some((ready, now)) = read_tls_game_time() else {
        return sites::original_zone_contains()(zone, pos_ptr);
    };
    let Some(pos_bits) = (pos_ptr != 0).then(|| Address::new(pos_ptr).read::<[u32; 3]>()).flatten() else {
        return sites::original_zone_contains()(zone, pos_ptr);
    };
    let Some(zone_state_hash) = read_zone_state_hash(zone) else {
        return sites::original_zone_contains()(zone, pos_ptr);
    };
    let Some(key) = zone_contains_key(zone, pos_bits, ready, now, zone_state_hash) else {
        return sites::original_zone_contains()(zone, pos_ptr);
    };
    if let Some(cached) = CACHE.lookup(tick, key) {
        let val = (cached & 1) as u8;
        HITS[IDX_ZONE_CONTAINS].fetch_add(1, Relaxed);
        if mode == 2 && active_allowed() {
            SAVED[IDX_ZONE_CONTAINS].fetch_add(1, Relaxed);
            return val;
        }
        let orig = sites::original_zone_contains()(zone, pos_ptr);
        if mode == 1 {
            record_verify(IDX_ZONE_CONTAINS, (orig != 0) == (val != 0));
        }
        return orig;
    }
    MISSES[IDX_ZONE_CONTAINS].fetch_add(1, Relaxed);
    let orig = sites::original_zone_contains()(zone, pos_ptr);
    let _ = CACHE.insert(tick, key, u64::from(orig != 0));
    orig
}

/// Hook entry for `U::FactionClass::HasLicence` (`0x9dd220` / `0x9dd340`).
extern "C" fn has_licence_hook(holder: usize, licence_type: u32, issuer: usize) -> u8 {
    let mode = super::search_mode_now();
    if mode == 0 {
        return sites::original_has_licence()(holder, licence_type, issuer);
    }
    CALLS[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
    if let Some(early) = has_licence_early_out(holder, licence_type, issuer) {
        HITS[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
        if mode == 2 && active_allowed() {
            SAVED[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
            return early;
        }
        let orig = sites::original_has_licence()(holder, licence_type, issuer);
        if mode == 1 {
            record_verify(IDX_HAS_LICENCE, (orig != 0) == (early != 0));
        }
        return orig;
    }
    if !sim_cache_allowed() {
        return sites::original_has_licence()(holder, licence_type, issuer);
    }
    let tick = gate::tick();
    let Some((tree_struct_hash, node_vec_hash)) = read_licence_tree_fingerprint(holder, licence_type, issuer)
    else {
        return sites::original_has_licence()(holder, licence_type, issuer);
    };
    let Some(key) = has_licence_key(holder, licence_type, issuer, tree_struct_hash, node_vec_hash) else {
        return sites::original_has_licence()(holder, licence_type, issuer);
    };
    if let Some(cached) = CACHE.lookup(tick, key) {
        let val = (cached & 1) as u8;
        HITS[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
        if mode == 2 && active_allowed() {
            SAVED[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
            return val;
        }
        let orig = sites::original_has_licence()(holder, licence_type, issuer);
        if mode == 1 {
            record_verify(IDX_HAS_LICENCE, (orig != 0) == (val != 0));
        }
        return orig;
    }
    MISSES[IDX_HAS_LICENCE].fetch_add(1, Relaxed);
    let orig = sites::original_has_licence()(holder, licence_type, issuer);
    let _ = CACHE.insert(tick, key, u64::from(orig != 0));
    orig
}

/// Hook entry for `U::TurretManager::UpdateWeaponMode` (`0x4ef380` / `0x4ef4a0`).
extern "C" fn turret_update_mode_hook(manager: usize, turret: usize) {
    let mode = super::script_mode_now();
    if mode == 0 || !gate::active() || gate::boot_phase() != 3 {
        sites::original_turret_update()(manager, turret);
        return;
    }
    CALLS[IDX_TURRET_UPDATE_MODE].fetch_add(1, Relaxed);
    let Some(before) = read_turret_snap(turret) else {
        sites::original_turret_update()(manager, turret);
        return;
    };
    let Some((ready, now)) = read_tls_game_time() else {
        sites::original_turret_update()(manager, turret);
        return;
    };
    let eligible = turret_bypass_eligible(manager, &before, ready, now);
    if eligible {
        HITS[IDX_TURRET_UPDATE_MODE].fetch_add(1, Relaxed);
        if mode == 2 && active_allowed() {
            SAVED[IDX_TURRET_UPDATE_MODE].fetch_add(1, Relaxed);
            return;
        }
    }
    sites::original_turret_update()(manager, turret);
    if mode == 1
        && eligible
        && let Some(after) = read_turret_snap(turret)
    {
        record_verify(IDX_TURRET_UPDATE_MODE, turret_verify_unchanged(&before, &after));
    }
}

/// Hook entry for `Scripts::Value::Less` (`0xcca610` / `0xcca730`).
extern "C" fn value_less_hook(lhs: usize, rhs: usize, case_flag: u8) -> u8 {
    let mode = super::script_mode_now();
    if mode == 0 {
        return sites::original_value_less()(lhs, rhs, case_flag);
    }
    CALLS[IDX_VALUE_LESS].fetch_add(1, Relaxed);
    let (Some(lv), Some(rv)) = (read_script_val(lhs), read_script_val(rhs)) else {
        return sites::original_value_less()(lhs, rhs, case_flag);
    };
    let Some(fast) = value_less_fast(lv, rv) else {
        MISSES[IDX_VALUE_LESS].fetch_add(1, Relaxed);
        return sites::original_value_less()(lhs, rhs, case_flag);
    };
    HITS[IDX_VALUE_LESS].fetch_add(1, Relaxed);
    if mode == 2 && active_allowed() {
        SAVED[IDX_VALUE_LESS].fetch_add(1, Relaxed);
        return fast;
    }
    let orig = sites::original_value_less()(lhs, rhs, case_flag);
    if mode == 1 {
        record_verify(IDX_VALUE_LESS, (orig != 0) == (fast != 0));
    }
    orig
}

/// Return the typed `Code` pointer for M3 bypass site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_ZONE_CONTAINS => Some(Code::of::<ZoneContainsFn>(zone_contains_hook)),
        IDX_HAS_LICENCE => Some(Code::of::<HasLicenceFn>(has_licence_hook)),
        IDX_TURRET_UPDATE_MODE => Some(Code::of::<TurretUpdateFn>(turret_update_mode_hook)),
        IDX_VALUE_LESS => Some(Code::of::<ValueLessFn>(value_less_hook)),
        _ => None,
    }
}

/// Reset all M3 dispatch and shadow-verify counters at gate stop or test teardown.
pub(super) fn reset() {
    for c in &CALLS {
        c.store(0, Relaxed);
    }
    for h in &HITS {
        h.store(0, Relaxed);
    }
    for m in &MISSES {
        m.store(0, Relaxed);
    }
    for s in &SAVED {
        s.store(0, Relaxed);
    }
    for d in &SITE_DIFFS {
        d.store(0, Relaxed);
    }
    VERIFY_CHECKED.store(0, Relaxed);
    VERIFY_DIFFS.store(0, Relaxed);
}

/// Return intercepted call count for site `i`.
pub(super) fn site_calls(i: usize) -> u64 {
    CALLS.get(i).map_or(0, |c| c.load(Relaxed))
}

/// Return total verified hits across all M3 sites.
pub(super) fn hits_total() -> u64 {
    HITS.iter().map(|c| c.load(Relaxed)).sum()
}

/// Return total cache misses / non-eligible fallbacks across all M3 sites.
pub(super) fn misses_total() -> u64 {
    MISSES.iter().map(|c| c.load(Relaxed)).sum()
}

/// Return total X4 calls saved directly in Mode 2 across all M3 sites.
pub(super) fn saved_total() -> u64 {
    SAVED.iter().map(|c| c.load(Relaxed)).sum()
}

/// Return cumulative Mode 1 shadow-verify checks executed.
pub(super) fn verify_checked() -> u64 {
    VERIFY_CHECKED.load(Relaxed)
}

/// Return cumulative Mode 1 shadow-verify disagreements recorded.
pub(super) fn verify_diffs() -> u64 {
    VERIFY_DIFFS.load(Relaxed)
}
