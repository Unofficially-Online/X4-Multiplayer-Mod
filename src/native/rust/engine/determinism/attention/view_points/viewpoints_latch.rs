//! The latch: which objects are view points this step, the same on every PC. In step slot 6 of every admitted step:
//! with pilot slots each slot's ship (a dead slot seated in its spacesuit: that suit) in slot order, without the
//! slots left out (masked, nobody at it); without pilot slots X4's local player
//! object or the ship it sits in. When the set or a view point's zone changed, the chains of the old and new
//! view points are recomputed.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize};

use x4::{Address, CText, Cell, Component, Ordering};

use super::c_api;
use super::chains_refresh::{chain_refresh, class_find, sector_find, zone_find};
use super::neighbours::neighbours_refresh;
use super::phantoms_arm;
use super::state::STATE;
use super::types::*;
use crate::perf::sector_owner::views_apart;
use crate::players::slots::pilot_places;
use x4::data::Universe;

/// Cumulative remote viewpoints outside the local bubble observed or filtered by split attention.
static SATT_WOULD_SPLIT: AtomicU64 = AtomicU64::new(0);
/// Cumulative fast-path zone/sector cache hits avoiding redundant virtual `is_class` parent walks.
static ZONE_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
/// Portable sector keys of the currently latched players (`0` = unused slot; readable on frame thread).
static PLAYER_SECTOR_KEYS: [AtomicU64; POINTS_MAX] = [const { AtomicU64::new(0) }; POINTS_MAX];
/// Whose sector stands at the same place in `PLAYER_SECTOR_KEYS` (`0` = unused).
static PLAYER_SECTOR_SLOTS: [AtomicU32; POINTS_MAX] = [const { AtomicU32::new(0) }; POINTS_MAX];
/// Raw `U::Sector` runtime IDs of the currently latched players (`0` = unused; fast-path for `runtime_ids`).
static PLAYER_SECTOR_RIDS: [AtomicU64; POINTS_MAX] = [const { AtomicU64::new(0) }; POINTS_MAX];
/// Live ship/viewpoint addresses indexed by 1-based slot (`slot - 1`; `0` = absent).
static PLAYER_SHIP_ADDRS: [AtomicUsize; POINTS_MAX] = [const { AtomicUsize::new(0) }; POINTS_MAX];
/// Live ship/viewpoint runtime IDs indexed by 1-based slot (`slot - 1`; `0` = absent).
static PLAYER_SHIP_RIDS: [AtomicU64; POINTS_MAX] = [const { AtomicU64::new(0) }; POINTS_MAX];
/// Cached local player slot (`1..=POINTS_MAX`, `0` before first latch).
static LOCAL_SLOT_CACHED: AtomicU32 = AtomicU32::new(0);
/// Minimum simulation tick before split-attention drops remote viewpoints (lets boot/pilot_start placement settle).
const SPLIT_SETTLE_TICK: u64 = 45;

/// Return `true` when `sector_key` matches any latched player's current portable sector key.
pub(crate) fn is_player_sector_key(sector_key: u64) -> bool {
    if sector_key == 0 {
        return false;
    }
    PLAYER_SECTOR_KEYS.iter().any(|slot| slot.load(Ordering::Relaxed) == sector_key)
}

/// A latched player other than the one of `slot` is in the sector with the portable key `sector_key`.
pub(crate) fn other_player_in(sector_key: u64, slot: u32) -> bool {
    let players = PLAYER_SECTOR_KEYS.iter().zip(&PLAYER_SECTOR_SLOTS);
    sector_key != 0
        && players.into_iter().any(|(key, own)| {
            key.load(Ordering::Relaxed) == sector_key && own.load(Ordering::Relaxed) != slot
        })
}

/// The latched players' slots, each with the portable key of the sector that player is in, into `out`; those with one.
pub(crate) fn player_sectors(out: &mut [(u32, u64); POINTS_MAX]) -> &[(u32, u64)] {
    let mut count = 0;
    for (key, slot) in PLAYER_SECTOR_KEYS.iter().zip(&PLAYER_SECTOR_SLOTS) {
        let seat = (slot.load(Ordering::Relaxed), key.load(Ordering::Relaxed));
        if seat.0 != 0 && seat.1 != 0 {
            out[count] = seat;
            count += 1;
        }
    }
    out.sort_unstable_by_key(|&(slot, _)| if slot == 0 { u32::MAX } else { slot });
    &out[..count]
}

/// Return `true` when `sector_rid` matches any latched player's current `U::Sector` runtime ID.
pub(crate) fn is_player_sector_rid(sector_rid: u64) -> bool {
    if sector_rid == 0 {
        return false;
    }
    PLAYER_SECTOR_RIDS.iter().any(|slot| slot.load(Ordering::Relaxed) == sector_rid)
}

/// The latched players' slots whose current `U::Sector` has the runtime ID `sector_rid`.
pub(crate) fn slots_in(sector_rid: u64) -> impl Iterator<Item = u32> {
    let players = PLAYER_SECTOR_RIDS.iter().zip(&PLAYER_SECTOR_SLOTS);
    let own = move |rid: &AtomicU64| sector_rid != 0 && rid.load(Ordering::Relaxed) == sector_rid;
    players.filter(move |(rid, _)| own(rid)).map(|(_, slot)| slot.load(Ordering::Relaxed))
}

/// Return the cached local player slot (`1..=POINTS_MAX`, or `0` if not yet latched).
pub(crate) fn local_slot_now() -> u32 {
    LOCAL_SLOT_CACHED.load(Ordering::Relaxed)
}

/// Return the live `Address` of 1-based player `slot`'s latched ship/viewpoint, if present.
pub(crate) fn player_ship_addr(slot: u32) -> Option<Address> {
    if slot == 0 || (slot as usize) > POINTS_MAX {
        return None;
    }
    let addr = PLAYER_SHIP_ADDRS[(slot - 1) as usize].load(Ordering::Relaxed);
    (addr != 0).then_some(Address::new(addr))
}

/// The ship or station player `slot` was in at the last latch; None once it is gone.
pub(crate) fn player_ship(slot: u32) -> Option<Component> {
    let index = (slot as usize).checked_sub(1).filter(|&index| index < POINTS_MAX)?;
    let runtime = PLAYER_SHIP_RIDS[index].load(Ordering::Relaxed);
    if runtime == 0 { None } else { x4::registry::find(runtime) }
}

/// The ship or station of player `slot`, if this PC left their view out at the last latch and it is still there. On any thread.
pub(crate) fn left_out(slot: u32) -> Option<Address> {
    let ship = player_ship_addr(slot)?;
    let runtime = PLAYER_SHIP_RIDS[(slot - 1) as usize].load(Ordering::Relaxed);
    let is_out = runtime != 0 && STATE.latched.get() != 0 && slot_index_find(slot).is_none();
    let id = || ship.offset(x4::data::component::RUNTIME_ID.offset).read::<u64>();
    (is_out && id() == Some(runtime)).then_some(ship)
}

/// Return the live `Address` of the latched player ship matching runtime ID `rid`, if any.
pub(crate) fn player_ship_addr_by_rid(rid: u64) -> Option<Address> {
    if rid == 0 {
        return None;
    }
    for idx in 0..POINTS_MAX {
        if PLAYER_SHIP_RIDS[idx].load(Ordering::Relaxed) == rid {
            let addr = PLAYER_SHIP_ADDRS[idx].load(Ordering::Relaxed);
            if addr != 0 {
                return Some(Address::new(addr));
            }
        }
    }
    None
}

/// Return the 1-based player slot whose latched ship has runtime ID `rid` (`0` if none).
pub(crate) fn player_slot_by_rid(rid: u64) -> u32 {
    if rid == 0 {
        return 0;
    }
    PLAYER_SHIP_RIDS
        .iter()
        .position(|ship| ship.load(Ordering::Relaxed) == rid)
        .map_or(0, |idx| (idx + 1) as u32)
}

/// Per-index direct-parent zone & sector fast-path cache entry (100% bit-exact equivalent to `zone_find`).
#[derive(Clone, Copy)]
struct ZoneCacheEntry {
    /// Cached latched view point object handle.
    point: Option<Component>,
    /// Verified runtime ID of `point` at cache time.
    point_id: u64,
    /// Cached enclosing `U::Zone` (strictly distinct from `point`, and direct parent of `point`).
    zone: Option<Component>,
    /// Verified non-zero runtime ID of `zone` at cache time.
    zone_id: u64,
    /// Cached enclosing `U::Sector` (direct parent of `zone`, when known).
    sector: Option<Component>,
    /// Verified non-zero runtime ID of `sector` at cache time.
    sector_id: u64,
    /// Cross-client portable key of `sector` (`0` = unmapped / `KEY_NONE`).
    sector_key: u64,
}

impl ZoneCacheEntry {
    /// Empty invalidated cache slot.
    const EMPTY: Self =
        Self { point: None, point_id: 0, zone: None, zone_id: 0, sector: None, sector_id: 0, sector_key: 0 };
}

/// Process-wide `.bss` fast-path cache for stationary / same-zone player viewpoints (cleared on session reset).
static ZONE_CACHE: Cell<[ZoneCacheEntry; POINTS_MAX]> = Cell::new([ZoneCacheEntry::EMPTY; POINTS_MAX]);

/// Pure predicate checking whether a cached direct-parent zone entry is mathematically guaranteed bit-exact.
#[inline]
fn zone_cache_valid(
    same_point: bool,
    point_id: u64,
    cached_point_id: u64,
    direct_parent_is_zone: bool,
    point_is_zone: bool,
    cached_zone_id: u64,
    live_zone_id: Option<u64>,
) -> bool {
    same_point
        && point_id != 0
        && point_id == cached_point_id
        && direct_parent_is_zone
        && !point_is_zone
        && cached_zone_id != 0
        && live_zone_id == Some(cached_zone_id)
}

/// Resolve `point`'s zone using the direct-parent fast-path cache before falling back to `zone_find`.
fn cached_zone_find(index: usize, point: Option<Component>, point_id: u64) -> (Option<Component>, u64) {
    let Some(comp) = point else {
        ZONE_CACHE.with_mut(|c| c[index] = ZoneCacheEntry::EMPTY);
        return (None, 0);
    };
    let entry = ZONE_CACHE.with_mut(|c| c[index]);
    if let Some(zone) = entry.zone {
        let direct = comp.parent();
        if zone_cache_valid(
            entry.point == point,
            point_id,
            entry.point_id,
            direct == Some(zone),
            point == Some(zone),
            entry.zone_id,
            zone.runtime_id(),
        ) {
            ZONE_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            return (Some(zone), entry.zone_id);
        }
    }
    let found = zone_find(point);
    let zone_id = found.and_then(Component::runtime_id).unwrap_or(0);
    let cacheable = found.is_some() && found != point && zone_id != 0 && comp.parent() == found;
    let next = if cacheable {
        ZoneCacheEntry { point, point_id, zone: found, zone_id, sector: None, sector_id: 0, sector_key: 0 }
    } else {
        ZoneCacheEntry::EMPTY
    };
    ZONE_CACHE.with_mut(|c| c[index] = next);
    (found, zone_id)
}

/// Resolve a sector runtime ID to its cross-client portable key (`0` when unmapped / `KEY_NONE`).
fn portable_sector_key(sec_rid: u64) -> u64 {
    if sec_rid == 0 {
        return 0;
    }
    let mut klass: x4::c::c_uint = 0;
    let key = c_api::world_identity_key(sec_rid, &mut klass);
    if key == 0 || klass == c_api::world_key_none() { 0 } else { key }
}

/// Resolve `point`'s `(portable_sector_key, raw_sector_rid)` using the direct-parent cache before `sector_find`.
fn cached_point_sector_info(index: usize, point: Option<Component>, point_id: u64) -> (u64, u64) {
    let Some(comp) = point else { return (0, 0) };
    let entry = ZONE_CACHE.with_mut(|c| c[index]);
    if let (Some(zone), Some(sec)) = (entry.zone, entry.sector)
        && zone_cache_valid(
            entry.point == point,
            point_id,
            entry.point_id,
            comp.parent() == Some(zone),
            point == Some(zone),
            entry.zone_id,
            zone.runtime_id(),
        )
        && entry.sector_id != 0
        && entry.sector_key != 0
        && zone.parent() == Some(sec)
        && sec.runtime_id() == Some(entry.sector_id)
    {
        ZONE_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        return (entry.sector_key, entry.sector_id);
    }
    let sec = sector_find(point);
    let sec_rid = sec.and_then(Component::runtime_id).unwrap_or(0);
    let sec_key = portable_sector_key(sec_rid);
    if let (Some(sec_comp), Some(zone)) = (sec, entry.zone)
        && sec_rid != 0
        && sec_key != 0
        && entry.point == point
        && entry.point_id == point_id
        && zone.parent() == Some(sec_comp)
    {
        ZONE_CACHE.with_mut(|c| {
            c[index].sector = Some(sec_comp);
            c[index].sector_id = sec_rid;
            c[index].sector_key = sec_key;
        });
    }
    (sec_key, sec_rid)
}

/// Return cumulative remote viewpoints outside the local bubble (`satt_would_split`).
pub fn satt_would_split() -> u64 {
    SATT_WOULD_SPLIT.load(Ordering::Relaxed)
}

/// Fold a 64-bit sector runtime ID into a non-zero `u32` for `split_attention::update_player`.
fn fold_sector_id(rid: u64) -> u32 {
    if rid == 0 {
        return 0;
    }
    let folded = (rid as u32) ^ ((rid >> 32) as u32);
    if folded == 0 { 1 } else { folded }
}

/// Guarded read of a latched view point's `[x, y, z]` pose translation (`[0.0; 3]` when unreadable).
fn point_pos(point: Option<Component>) -> [f32; 3] {
    let Some(component) = point else { return [0.0; 3] };
    let Some(pose_ptr) = x4::Address::of(component).offset(x4::data::component::VIEW0_POSE).read::<usize>()
    else {
        return [0.0; 3];
    };
    if pose_ptr == 0 {
        return [0.0; 3];
    }
    let Some(pos) = x4::Address::new(pose_ptr).read::<[f32; 3]>() else {
        return [0.0; 3];
    };
    [
        if pos[0].is_finite() { pos[0] } else { 0.0 },
        if pos[1].is_finite() { pos[1] } else { 0.0 },
        if pos[2].is_finite() { pos[2] } else { 0.0 },
    ]
}

/// Apply opt-in split-attention observe counting (`mode == 1`) or active bubble filtering (`mode == 2`).
fn split_attention_filter(
    mode: u32,
    local_slot: u32,
    set: &mut LatchSet,
    mut in_bubble: impl FnMut(u32, u32) -> bool,
) -> (u32, u32) {
    if mode == 0 || local_slot == 0 {
        return (set.count, 0);
    }
    let total = (set.count as usize).min(POINTS_MAX);
    let mut would_split = 0u32;
    let mut write = 0usize;
    for read in 0..total {
        let slot = u32::from(set.slots[read]);
        let keep = slot == local_slot || in_bubble(local_slot, slot);
        if !keep {
            would_split += 1;
        }
        if mode == 2 && keep {
            if write != read {
                set.points[write] = set.points[read];
                set.ids[write] = set.ids[read];
                set.slots[write] = set.slots[read];
            }
            write += 1;
        }
    }
    if mode == 2 {
        for idx in write..total {
            set.points[idx] = None;
            set.ids[idx] = 0;
            set.slots[idx] = 0;
        }
        set.count = write as u32;
        (write as u32, would_split)
    } else {
        (total as u32, would_split)
    }
}

/// Feed latched player portable sector keys into `perf_engine::split_attention` and apply Mode 1/2 policy.
fn split_attention_apply(tick: u64, set: &mut LatchSet) {
    let mode = x4::perf_hooks::satt_mode();
    let oos_active = x4::perf_hooks::oos_stride_mode() != 0 || crate::perf::oos_stride::ai_budget_enabled();
    let owners = crate::perf::sector_owner::requested();
    if (mode == 0 && !oos_active && !owners) || set.count == 0 {
        return;
    }
    let local_slot = c_api::local_slot();
    LOCAL_SLOT_CACHED.store(local_slot, Ordering::Relaxed);
    let mut local_sector = 0u32;
    let mut remote_sector = 0u32;
    let mut between = 0u32;
    let total = (set.count as usize).min(POINTS_MAX);
    for idx in 0..POINTS_MAX {
        PLAYER_SHIP_ADDRS[idx].store(0, Ordering::Relaxed);
        PLAYER_SHIP_RIDS[idx].store(0, Ordering::Relaxed);
    }
    for (index, slot_key) in PLAYER_SECTOR_KEYS.iter().enumerate() {
        if index >= total {
            slot_key.store(0, Ordering::Relaxed);
            PLAYER_SECTOR_RIDS[index].store(0, Ordering::Relaxed);
            continue;
        }
        let slot = u32::from(set.slots[index]);
        if slot != 0 {
            let (sec_key, sec_rid) = cached_point_sector_info(index, set.points[index], set.ids[index]);
            PLAYER_SECTOR_SLOTS[index].store(slot, Ordering::Relaxed);
            PLAYER_SECTOR_RIDS[index].store(sec_rid, Ordering::Relaxed);
            if (slot as usize) <= POINTS_MAX {
                let sidx = (slot - 1) as usize;
                let addr = set.points[index].map_or(0, |c| Address::of(c).value());
                PLAYER_SHIP_ADDRS[sidx].store(addr, Ordering::Relaxed);
                PLAYER_SHIP_RIDS[sidx].store(set.ids[index], Ordering::Relaxed);
            }
            // On a super highway a ship lies in no sector: its player's PC tells no place then, and the last one told stays.
            if sec_key == 0 {
                between |= 1 << ((slot - 1) % u32::BITS);
            }
            // where the player's own PC says they are: the PCs that are apart have that ship at different places
            let told = pilot_places::told(slot);
            let sec_key = told.map_or(sec_key, |(sector, _)| sector);
            slot_key.store(sec_key, Ordering::Relaxed);
            let sector_id = fold_sector_id(sec_key);
            let [x, y, z] = match told {
                Some((_, at)) => at,
                None if mode != 0 => point_pos(set.points[index]),
                None => [0.0; 3],
            };
            x4::perf_hooks::satt_update_player(slot, sector_id, x, y, z, tick);
            if slot == local_slot {
                local_sector = sector_id;
            } else if remote_sector == 0 && sector_id != 0 {
                remote_sector = sector_id;
            }
        } else {
            slot_key.store(0, Ordering::Relaxed);
            PLAYER_SECTOR_RIDS[index].store(0, Ordering::Relaxed);
        }
    }
    if mode == 0 {
        return;
    }
    crate::perf::bubble_remerge::note_live_sectors(local_sector, remote_sector);
    crate::perf::sector_owner::between_sectors(between);
    // Keep boot/tick-1 census and initial SetAttention settle symmetric across all peers before splitting.
    if tick < SPLIT_SETTLE_TICK {
        return;
    }
    // By an owners' rule a view counts by who works out what is near it, else by how far the players are apart.
    let (_, would_split) = split_attention_filter(mode, local_slot, set, |own, slot| {
        crate::perf::sector_owner::view_counts(slot)
            .unwrap_or_else(|| x4::perf_hooks::satt_in_local_bubble(own, slot))
    });
    if would_split != 0 {
        SATT_WOULD_SPLIT.fetch_add(u64::from(would_split), Ordering::Relaxed);
    }
}

// ---- Arming the sources (before the first step, on the frame thread) ----

/// gate.view_points_source(name): 'player' latches X4's player object, 'ship' the ship or station it occupies.
pub fn source_arm(name: Option<&[u8]>) -> bool {
    let mode = match name {
        Some(b"player") => SourceMode::PLAYER,
        Some(b"ship") => SourceMode::SHIP,
        _ => return false,
    };
    // After the first tick or from the reloaded UI, only an identical re-arm is accepted.
    if x4::gate::tick() != 0 || !x4::gate::on_frame_thread() {
        return STATE.source.armed.is_set() && STATE.source.mode.get() == mode;
    }
    STATE.source.mode.set(mode);
    STATE.source.armed.set(true);
    STATE.source.ship_misses.set(0);
    true
}

/// The arm functions' common guard: installed in 'players' mode, before the first step, on the frame thread.
fn arm_allowed() -> bool {
    STATE.installed.is_set()
        && STATE.mode.get() == Mode::PLAYERS
        && x4::gate::tick() == 0
        && x4::gate::on_frame_thread()
}

/// gate.view_points_mask(mask): the pilot slots that count (bit k-1 = slot k; measurement only).
pub fn mask_arm(mask: f64) -> bool {
    if !arm_allowed()
        || !mask.is_finite()
        || mask < 0.0
        || mask > MASK_ALL as f64
        || x4::math::floor(mask) != mask
    {
        return false;
    }
    STATE.source.slot_mask.set(x4::float::to_u32_c(mask));
    STATE.source.masked.set(0);
    true
}

/// gate.view_present(mode): a slot nobody is at is no view point (0 off, 1 'left', 2 'all').
pub fn present_arm(mode: f64) -> bool {
    if !arm_allowed() || (mode != 0.0 && mode != 1.0 && mode != 2.0) {
        return false;
    }
    c_api::view_present_set(x4::float::to_i32_c(mode));
    STATE.source.nobody.set(0);
    STATE.source.nobody_mask.set(0);
    true
}

/// The index in the latched list of pilot slot `slot`'s view point (a slot left out moves the later ones up).
pub fn slot_index_find(slot: u32) -> Option<usize> {
    let mut index = 0;
    while STATE.latched.get() != 0 && index < STATE.count.get() as usize && index < POINTS_MAX {
        if u32::from(STATE.slots.at(index)) == slot {
            return Some(index);
        }
        index += 1;
    }
    None
}

// ---- Taking the view points ----

/// A dead slot 2..N seated in its own spacesuit: that suit and its runtime ID (slot 1's suit is X4's player's).
fn dead_suit_find(slot: u32) -> Option<(Component, u64)> {
    if c_api::death_armed() == 0 || !(2..=c_api::PILOT_SLOTS).contains(&slot) {
        return None;
    }
    if c_api::dead_in_suit(slot) == 0 {
        return None;
    }
    let suit = c_api::seat_ship(slot)?;
    let runtime = c_api::seat_runtime(slot);
    if runtime == 0 {
        return None;
    }
    Some((suit, runtime))
}

/// Who walks without a ship keeps attention around the ship or station they stand in, never their own dying ship.
fn walk_container_find(slot: u32) -> Option<(Component, u64)> {
    if c_api::walks_shipless(slot) == 0 {
        return None;
    }
    let class = x4::data::class_id::proposed::CONTAINER as i32;
    let container = class_find(c_api::slot_parent(slot), class)?;
    let own = if slot == 1 { c_api::slot_runtime(0) } else { 0 };
    let id = container.runtime_id().filter(|&id| id != 0 && id != own)?;
    Some((container, id))
}

/// Only a known destination needs a new point: outside the ship's zone, or a station or ship that does not carry the
/// player's own. A ship that flew off without its player kept the point while it was still in the station's zone: a few
/// km away the station fell asleep, X4 took its inner rooms away and put the player who stood in one into space.
fn needs_point<T: Eq>(
    destination: Option<T>,
    ship_zone: impl FnOnce() -> Option<T>,
    carries_ship: impl FnOnce() -> bool,
) -> bool {
    destination.is_some() && (destination != ship_zone() || !carries_ship())
}

/// `container` carries the ship `own`: it is docked there, below one of its docking bays.
fn carries_ship(container: Component, own: Option<Component>) -> bool {
    let mut link = own;
    for _ in 0..CLASS_SEARCH_DEPTH {
        let Some(at) = link else { break };
        if at == container {
            return true;
        }
        link = at.parent();
    }
    false
}

/// A walker away from their ship needs attention and a physics scene around the container they stand in.
fn follow(slot: u32, ship: Option<Component>) -> Option<(Component, u64)> {
    let class = x4::data::class_id::proposed::CONTAINER as i32;
    let container = class_find(c_api::slot_parent(slot), class)?;
    let zone = zone_find(Some(container));
    if Some(container) == ship || !needs_point(zone, || zone_find(ship), || carries_ship(container, ship)) {
        return None;
    }
    let id = container.runtime_id().filter(|&id| id != 0)?;
    Some((container, id))
}

/// With pilot slots: each slot's ship, or a dead slot's suit, in slot order, without the slots left out.
fn slots_latch(tick: u64, set: &mut LatchSet) {
    set.source = LatchSource::SLOTS;
    for index in 0..(c_api::pilot_slot_count() as usize).min(POINTS_MAX) {
        let slot = index as u32 + 1;
        let mut wanted = c_api::slot_runtime(index as u32);
        let mut object = c_api::slot_object(index as u32);
        let mut suit = false;
        if c_api::slot_someone(slot, tick) == 0 {
            // native_gate_view_present
            STATE.source.nobody.bump();
            set.nobody |= 1 << index;
            continue;
        }
        if object.is_none() {
            if let Some((dead_suit, runtime)) = dead_suit_find(slot) {
                object = Some(dead_suit);
                wanted = runtime;
                suit = true;
            } else if let Some((container, runtime)) = walk_container_find(slot) {
                object = Some(container);
                wanted = runtime;
            } else {
                continue;
            }
        }
        if (STATE.source.slot_mask.get() >> index) & 1 == 0 {
            STATE.source.masked.bump();
            continue;
        }
        let Some(mut id) = object.and_then(Component::runtime_id).filter(|&id| id == wanted) else {
            STATE.counts.unreadable.bump();
            continue;
        };
        if !suit && let Some((container, runtime)) = follow(slot, object) {
            object = Some(container);
            id = runtime;
            set.followed += 1;
        }
        let at = set.count as usize;
        set.points[at] = object;
        set.ids[at] = id;
        set.slots[at] = slot as u8;
        set.count += 1;
        set.suits += u32::from(suit);
    }
}

/// Without pilot slots: X4's local player object, or the container it occupies.
fn player_latch(set: &mut LatchSet) {
    set.source = LatchSource::PLAYER;
    let mut point = Universe::live().and_then(Universe::player);
    if let Some(player) = point
        && STATE.source.mode.get() == SourceMode::SHIP
    {
        match player.occupied_container() {
            Some(container) => {
                point = Some(container);
                set.source = LatchSource::SHIP;
            }
            None => STATE.source.ship_misses.bump(),
        }
    }
    if point.is_some() && STATE.source.slot_mask.get() & 1 == 0 {
        STATE.source.masked.bump();
        point = None;
    }
    let Some(point) = point else { return };
    if let Some(id) = point.runtime_id() {
        set.points[0] = Some(point);
        set.ids[0] = id;
        set.slots[0] = 1;
        set.count = 1;
    }
}

/// Each point's zone, and the zone it left when it is the same point in another sector than at the last latch
/// (and that zone still lives), and the zone it came into. True when a point or its zone differs from the last latch.
/// `apart`: a point is known again by its slot, not by its place (`sector_owner/views_apart`).
fn zones_latch(set: &mut LatchSet, apart: bool) -> bool {
    let mut changed = false;
    let latched = STATE.count.get() as usize;
    let slots = STATE.slots.get();
    for index in 0..set.count as usize {
        let (zone, zone_id) = cached_zone_find(index, set.points[index], set.ids[index]);
        set.zones[index] = zone;
        set.zone_ids[index] = zone_id;
        let was = if apart { views_apart::place_of(&slots, latched, set.slots[index]) } else { Some(index) };
        let Some(was) = was else {
            set.entered[index] = zone;
            changed = true;
            continue;
        };
        let old = STATE.before.zones.at(was);
        if STATE.latched.get() != 0
            && was < latched
            && set.points[index] == STATE.points.at(was)
            && set.ids[index] == STATE.ids.at(was)
            && set.zones[index].is_some()
            && old.is_some()
            && set.zones[index] != old
        {
            let old_id = old.and_then(Component::runtime_id);
            if old_id.is_some_and(|old_id| old_id != 0 && old_id == STATE.before.zone_ids.at(was))
                && sector_find(old) != sector_find(set.zones[index])
            {
                set.left[index] = old;
            }
        }
        if set.points[index] != STATE.points.at(was)
            || set.zones[index] != old
            || apart && set.ids[index] != STATE.ids.at(was)
        {
            set.entered[index] = set.zones[index];
            changed = true;
        } else if apart {
            set.stay |= 1 << index;
            set.stood |= 1 << was;
        }
    }
    changed
}

/// The new set becomes the latched set; the old one is kept as the set before when it changed.
fn points_store(set: &LatchSet, changed: bool) {
    if changed {
        for index in 0..STATE.count.get() as usize {
            STATE.before.points.set_at(index, STATE.points.at(index));
            STATE.before.ids.set_at(index, STATE.ids.at(index));
        }
        STATE.before.count.set(STATE.count.get());
    }
    STATE.points.store(set.points);
    STATE.ids.store(set.ids);
    STATE.count.set(set.count);
    STATE.before.source.set(set.source);
    STATE.before.suits.set(set.suits);
    STATE.before.followed.set(set.followed);
    if set.followed != 0 {
        STATE.before.follow_latches.bump();
    }
    STATE.slots.store(set.slots);
    STATE.source.nobody_mask.set(set.nobody);
    STATE.before.zones.store(set.zones);
    STATE.before.zone_ids.store(set.zone_ids);
    STATE.latched.set(1);
    STATE.counts.latches.bump();
}

/// Recomputes the chains a changed set touches: zones points left for another sector, the live player at the first
/// latch when slots are masked, the former points that still live, the new points (in that order); then the
/// neighbours of the zones points came into (of every point's zone when the refresh was owed). The points that stay as they
/// were are left alone where each view is worked out for itself (`set.stay`), unless the refresh was owed.
fn chains_refresh(tick: u64, set: &LatchSet, first: bool, owed: u32) {
    if let Some(before_refresh) = STATE.before_refresh.get() {
        before_refresh(tick);
        for left in set.left[..set.count as usize].iter().filter(|left| left.is_some()) {
            STATE.refresh.sector_moves.bump();
            chain_refresh(*left);
        }
    }
    if (first || owed & 2 != 0) && STATE.source.slot_mask.get() != MASK_ALL {
        let live = Universe::live().and_then(Universe::player);
        if live.is_some() {
            chain_refresh(live);
        }
    }
    let (stay, stood) = if owed == 0 { (set.stay, set.stood) } else { (0, 0) };
    views_apart::kept(stay);
    for index in (0..STATE.before.count.get() as usize).filter(|&index| stood >> index & 1 == 0) {
        let former = STATE.before.points.at(index);
        if former.and_then(Component::runtime_id) == Some(STATE.before.ids.at(index)) {
            chain_refresh(former);
        }
    }
    for index in (0..set.count as usize).filter(|&index| stay >> index & 1 == 0) {
        chain_refresh(set.points[index]);
    }
    neighbours_refresh(if owed != 0 { &set.zones } else { &set.entered });
}

/// Latches this tick's view points. Without `refresh` (a joiner's latch at its admission) no level is recomputed:
/// the session did that long before, and the latch at the next tick finds the same view points as the session's.
pub fn viewpoints_latch(tick: u64, refresh: bool) -> bool {
    let mut set = LatchSet::EMPTY;
    let first = STATE.latched.get() == 0;
    if first {
        ZONE_CACHE.with_mut(|c| c.fill(ZoneCacheEntry::EMPTY));
        for slot_key in &PLAYER_SECTOR_KEYS {
            slot_key.store(0, Ordering::Relaxed);
        }
        for slot_rid in &PLAYER_SECTOR_RIDS {
            slot_rid.store(0, Ordering::Relaxed);
        }
        for addr in &PLAYER_SHIP_ADDRS {
            addr.store(0, Ordering::Relaxed);
        }
        for rid in &PLAYER_SHIP_RIDS {
            rid.store(0, Ordering::Relaxed);
        }
    }
    if c_api::pilot_slot_count() != 0 {
        slots_latch(tick, &mut set);
    } else {
        player_latch(&mut set);
    }
    split_attention_apply(tick, &mut set);
    let mut changed = STATE.latched.get() == 0 || set.count != STATE.count.get();
    if zones_latch(&mut set, views_apart::is_so()) {
        changed = true;
    }
    points_store(&set, changed);
    let owed = STATE.refresh.owed.get();
    let refreshing = refresh && (changed || owed != 0) && STATE.mode.get() == Mode::PLAYERS;
    if refreshing && STATE.refresh_hold.get().is_some_and(|hold| hold() != 0) {
        STATE.refresh.owed.set(1 | if first { 2 } else { owed & 2 });
        STATE.refresh_holds.bump();
    } else if refreshing {
        STATE.refresh.owed.set(0);
        chains_refresh(tick, &set, first, owed);
    }
    if STATE.phantoms.players.get() != 0 {
        phantoms_arm::phantoms_latch(tick, refresh);
    }
    // Cutscene camera shots noted or ended since the last latch.
    c_api::cutscene_cameras_latch();
    true
}

/// gate.view_points_frame(tick): step slot 6 of every admitted step, on the frame thread, under the lock. A failed
/// guard counts as a failure: the next gate check stops the gate.
pub fn frame_latch(tick: u64) -> bool {
    if !STATE.installed.is_set()
        || !STATE.lock_ready.is_set()
        || !x4::gate::active()
        || !x4::gate::on_frame_thread()
        || tick != x4::gate::tick()
    {
        STATE.arming.stage.set(CText::of(c"frame_guard"));
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    STATE.lock.with(|| viewpoints_latch(tick, true))
}

#[cfg(test)]
mod tests {
    use super::{
        LatchSet, fold_sector_id, needs_point, points_store, split_attention_filter, zone_cache_valid,
        zones_latch,
    };

    /// Build a 4-player synthetic `LatchSet` for split-attention filtering unit tests.
    fn four_player_set() -> LatchSet {
        let mut set = LatchSet::EMPTY;
        for idx in 0..4usize {
            set.ids[idx] = 0x1000 + idx as u64;
            set.slots[idx] = (idx + 1) as u8;
        }
        set.count = 4;
        set
    }

    /// The views of the players in `slots`, with the numbers `ids`.
    fn views(slots: &[u8], ids: &[u64]) -> LatchSet {
        let mut set = LatchSet::EMPTY;
        set.slots[..slots.len()].copy_from_slice(slots);
        set.ids[..ids.len()].copy_from_slice(ids);
        set.count = slots.len() as u32;
        set
    }

    /// Where each view is worked out for itself those that stay are known by their slots, whatever place they move up to: when
    /// one goes, comes back or has another ship, the others are left alone.
    #[test]
    fn a_view_that_goes_moves_no_other() {
        let latch = |slots: &[u8], ids: &[u64]| {
            let mut set = views(slots, ids);
            let changed = zones_latch(&mut set, true);
            points_store(&set, true);
            (changed, set.stay, set.stood)
        };
        assert_eq!(latch(&[1, 3, 4], &[10, 30, 40]), (true, 0, 0), "all of them come");
        assert_eq!(latch(&[3, 4], &[30, 40]), (false, 0b11, 0b110), "the first one goes");
        assert_eq!(latch(&[1, 3, 4], &[10, 30, 40]), (true, 0b110, 0b11), "it is back");
        assert_eq!(latch(&[1, 3, 4], &[10, 31, 40]), (true, 0b101, 0b101), "another ship");
    }

    /// An unknown destination is none; in a shared zone the point stays on the ship only while the place carries it.
    #[test]
    fn follow_unless_the_place_carries_the_ship() {
        let unread = || -> bool { panic!("unexpected read") };
        assert!(!needs_point(None::<u32>, || panic!("unexpected ship read"), unread));
        assert!(!needs_point(Some(3), || Some(3), || true));
        assert!(needs_point(Some(3), || Some(3), || false));
        assert!(needs_point(Some(3), || Some(4), unread));
        assert!(needs_point(Some(3), || None, unread));
    }

    /// Mode 0 (default OFF) is a 100% no-op; Mode 1 (observe) counts splits without mutating viewpoints;
    /// Mode 2 (active) collapses `LatchSet` strictly to the local client's merged attention bubble.
    #[test]
    fn split_attention_modes_off_observe_and_active() {
        assert_eq!(fold_sector_id(0), 0);
        assert_eq!(fold_sector_id(101), 101);
        assert_eq!(fold_sector_id(0x0000_0001_0000_0001), 1);

        // Mode 0 (default OFF): untouched set, callback never invoked.
        let mut set_off = four_player_set();
        let (kept, would_split) = split_attention_filter(0, 1, &mut set_off, |_, _| panic!("off mode"));
        assert_eq!((kept, would_split), (4, 0));
        assert_eq!(set_off.count, 4);
        assert_eq!(&set_off.slots[..4], &[1, 2, 3, 4]);

        // Bubble layout: {1, 3} merged in sector 101; slot 2 solo in 202; slot 4 solo in 303.
        let same_bubble = |local: u32, other: u32| (local == 1 && other == 3) || (local == 3 && other == 1);

        // Mode 1 (observe): counts 2 remote viewpoints that would split off, keeps all 4 intact.
        let mut set_obs = four_player_set();
        let (kept, would_split) = split_attention_filter(1, 1, &mut set_obs, same_bubble);
        assert_eq!((kept, would_split), (4, 2));
        assert_eq!(set_obs.count, 4);
        assert_eq!(&set_obs.slots[..4], &[1, 2, 3, 4]);
        assert_eq!(&set_obs.ids[..4], &[0x1000, 0x1001, 0x1002, 0x1003]);

        // Mode 2 (active, slot 1): retains only merged bubble {1, 3} and clears tail.
        let mut set_act = four_player_set();
        let (kept, would_split) = split_attention_filter(2, 1, &mut set_act, same_bubble);
        assert_eq!((kept, would_split), (2, 2));
        assert_eq!(set_act.count, 2);
        assert_eq!(&set_act.slots[..4], &[1, 3, 0, 0]);
        assert_eq!(&set_act.ids[..4], &[0x1000, 0x1002, 0, 0]);

        // Mode 2 (active, solo slot 2): collapses from O(N=4) down to O(1) (only slot 2).
        let mut set_solo = four_player_set();
        let (kept, would_split) = split_attention_filter(2, 2, &mut set_solo, same_bubble);
        assert_eq!((kept, would_split), (1, 3));
        assert_eq!(set_solo.count, 1);
        assert_eq!(&set_solo.slots[..4], &[2, 0, 0, 0]);
        assert_eq!(set_solo.ids[0], 0x1001);
    }

    /// Ring-highway loop viewpoint check: opposite-direction pass-bys vs same-sector catch-up in Modes 1 & 2.
    #[test]
    fn split_attention_ring_highway_viewpoints() {
        let mut obs_total_would_split = 0u32;
        let mut active_solo_ticks = 0u32;
        let mut active_merged_ticks = 0u32;
        let mut merged = false;
        let mut sep_ticks = 0u32;
        let mut p1 = 0u32;
        let mut p2 = 4u32;

        for tick in 1..=30u32 {
            p1 = (p1 + 1) % 10;
            p2 = if tick <= 18 { (p2 + 9) % 10 } else { p1 };
            if p1 == p2 {
                merged = true;
                sep_ticks = 0;
            } else if merged {
                sep_ticks += 1;
                if sep_ticks >= 4 {
                    merged = false;
                    sep_ticks = 0;
                }
            }

            let mut obs = LatchSet::EMPTY;
            obs.slots[0] = 1;
            obs.slots[1] = 2;
            obs.ids[0] = 0x11;
            obs.ids[1] = 0x22;
            obs.count = 2;
            let (obs_kept, obs_split) = split_attention_filter(1, 1, &mut obs, |_, _| merged);
            assert_eq!(obs_kept, 2);
            obs_total_would_split += obs_split;

            let mut act = obs;
            let (act_kept, _) = split_attention_filter(2, 1, &mut act, |_, _| merged);
            if merged {
                assert_eq!(act_kept, 2);
                active_merged_ticks += 1;
            } else {
                assert_eq!(act_kept, 1);
                assert_eq!(act.slots[0], 1);
                active_solo_ticks += 1;
            }
        }
        assert!(obs_total_would_split > 0);
        assert!(active_solo_ticks > 0);
        assert!(active_merged_ticks >= 12);
    }

    /// Direct-parent zone fast-path cache hits only when point, RID, direct parent, and zone RID all match.
    #[test]
    fn zone_cache_fast_path_invalidation_is_exact() {
        assert!(zone_cache_valid(true, 0x101, 0x101, true, false, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(false, 0x101, 0x101, true, false, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(true, 0x101, 0x102, true, false, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(true, 0, 0, true, false, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(true, 0x101, 0x101, false, false, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(true, 0x101, 0x101, true, true, 0x202, Some(0x202)));
        assert!(!zone_cache_valid(true, 0x101, 0x101, true, false, 0x202, Some(0x203)));
        assert!(!zone_cache_valid(true, 0x101, 0x101, true, false, 0x202, None));
    }
}
