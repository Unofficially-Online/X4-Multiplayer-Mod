//! Live Seamless Bubble Re-Merge Bridge (`X4MP_BUBBLE_REMERGE=0|1|2`; unset: `2` with `X4MP_SPLIT_ATTENTION=2`,
//! else `0`). Isolates high-attention transient `AutoIDMap` allocations. Mode 1 also sends each player's ship as
//! `X4SA` frames and compares; no mode writes what came from another PC into the world. Every PC computes every
//! ship from the same inputs. A frame arrives at another step on every PC, or never, its rotation and shields are
//! rounded, and the PC that sent it keeps its own values: written into the world it makes the PCs differ.

pub(crate) mod autoid_lane;
#[allow(dead_code)]
pub(crate) mod puppet_sync;
#[allow(dead_code)]
pub(crate) mod sector_heal;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, gate, net, perf_hooks};

use crate::determinism::attention::view_points;
use puppet_sync::{
    FRAME_OVERHEAD, MAX_DELTAS_PER_FRAME, PuppetEntityDelta, DELTA_WIRE_BYTES,
};
use sector_heal::{DEFAULT_ORPHAN_MAP_CAP, MergeOutcome, OrphanRidMap};

/// Environment variable controlling the seamless bubble re-merge bridge (`0` off, `1` observe, `2` active).
pub(crate) const SWITCH_KEY: &CStr = c"X4MP_BUBBLE_REMERGE";
/// Mode `0`: disabled (default; zero hooks installed, zero telemetry bytes emitted).
pub(crate) const MODE_OFF: u32 = 0;
/// Mode `1`: shadow-observe transient `AutoIDMap` shifts, puppet capture, and merge diffs without mutating X4.
pub(crate) const MODE_OBSERVE: u32 = 1;
/// Mode `2`: active transient-lane isolation. No `X4SA` ship frames: neither sent, nor read, nor written.
pub(crate) const MODE_ACTIVE: u32 = 2;

/// Sentinel stored in `MODE` before `X4MP_BUBBLE_REMERGE` has been read from the environment.
const UNREAD: u32 = u32::MAX;
/// Minimum admitted tick before split-bubble transient routing may engage (blocks `save_009` T+2 boot splits).
pub(crate) const MIN_SETTLED_TICK: u64 = 4;

/// Return `true` when `sector_id` is a settled live sector (not `0` or `-1` / `u32::MAX` during boot).
pub(crate) const fn is_settled_sector(sector_id: u32) -> bool {
    sector_id != 0 && sector_id != u32::MAX
}

/// Return `true` when split-bubble transient routing is safe to engage (post-boot & settled sectors).
pub(crate) const fn can_engage_split(tick: u64, local_sector_id: u32, remote_sector_id: u32) -> bool {
    tick >= MIN_SETTLED_TICK && is_settled_sector(local_sector_id) && is_settled_sector(remote_sector_id)
}

/// Cached `X4MP_BUBBLE_REMERGE` mode (`0`, `1`, `2`, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Most recent admitted simulation tick stepped by `on_step`.
static LAST_TICK: AtomicU64 = AtomicU64::new(0);
/// Pending merge events signaled by `BubblePlanner` awaiting sector reconciliation.
static PENDING_MERGES: AtomicU32 = AtomicU32::new(0);
/// Most recent live local player sector ID reported by `view_points` (`0` = unsettled/not reported).
static LIVE_LOCAL_SECTOR: AtomicU32 = AtomicU32::new(0);
/// Most recent live remote player sector ID reported by `view_points` (`0` = unsettled/not reported).
static LIVE_REMOTE_SECTOR: AtomicU32 = AtomicU32::new(0);
/// Process-wide fixed-capacity `.bss` orphan RID translation map (`authority_rid <-> local_rid`).
static ORPHAN_MAP: Cell<[OrphanRidMap<DEFAULT_ORPHAN_MAP_CAP>; 1]> = Cell::new([OrphanRidMap::new()]);
/// Capacity of the `.bss` lock-free `X4SA` puppet receive inbox and remote-bubble snapshot cache.
const PUPPET_INBOX_CAP: usize = 16;
/// Spinlock guarding `PUPPET_INBOX` between UDP datagram receive (main thread) and step apply (frame thread).
static INBOX_LOCK: AtomicBool = AtomicBool::new(false);
/// Number of staged `PuppetEntityDelta` records waiting in `PUPPET_INBOX`.
static INBOX_COUNT: AtomicU32 = AtomicU32::new(0);
/// Staged incoming `X4SA` puppet deltas awaiting frame-thread apply.
static PUPPET_INBOX: Cell<[PuppetEntityDelta; PUPPET_INBOX_CAP]> =
    Cell::new([PuppetEntityDelta::EMPTY; PUPPET_INBOX_CAP]);
/// Latest received remote `PuppetEntityDelta` snapshots cached for in-place merge reconciliation.
static LAST_REMOTE_DELTAS: Cell<[PuppetEntityDelta; PUPPET_INBOX_CAP]> =
    Cell::new([PuppetEntityDelta::EMPTY; PUPPET_INBOX_CAP]);
/// Number of valid entries in `LAST_REMOTE_DELTAS`.
static LAST_REMOTE_COUNT: AtomicU32 = AtomicU32::new(0);
/// Remaining grace ticks after a split->merge transition so re-elevation `SetAttention` stays isolated.
static MERGE_GRACE_TICKS: AtomicU32 = AtomicU32::new(0);
/// Previous step's active split flag to detect `true -> false` bubble merges automatically.
static PREV_SPLIT_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Acquire `INBOX_LOCK` with bounded spin (non-blocking fail-closed if contended).
fn try_lock_inbox() -> bool {
    for _ in 0..64 {
        if INBOX_LOCK.compare_exchange(false, true, Acquire, Relaxed).is_ok() {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

/// Return `true` when `X4MP_BUBBLE_REMERGE=2` and disjoint split-attention bubbles are currently active.
pub(crate) fn split_routing_active() -> bool {
    mode_now() == MODE_ACTIVE && autoid_lane::split_active()
}

/// Whether this mode sends and reads the players' ships as `X4SA` frames: only the one that compares.
const fn ship_frames(mode: u32) -> bool {
    mode == MODE_OBSERVE
}

/// Decode one incoming binary `X4SA` datagram from the relay socket and stage remote deltas for step apply.
pub(crate) fn on_x4sa_datagram(data: &[u8]) {
    if !ship_frames(mode_now()) || data.len() < FRAME_OVERHEAD {
        return;
    }
    let local_slot = view_points::local_slot_now();
    if local_slot != 0 && u32::from(data[16]) == local_slot {
        return;
    }
    let mut decoded = [PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME];
    let Some((_tick, _bubble_id, count)) = puppet_sync::decode_x4sa_frame(data, &mut decoded) else {
        return;
    };
    if count == 0 || !try_lock_inbox() {
        return;
    }
    PUPPET_INBOX.with_mut(|inbox| {
        let mut cur = (INBOX_COUNT.load(Relaxed) as usize).min(PUPPET_INBOX_CAP);
        for d in decoded.iter().take(count) {
            if d.rid == 0 {
                continue;
            }
            if let Some(slot) = inbox[..cur].iter_mut().find(|e| e.rid == d.rid) {
                *slot = *d;
            } else if cur < PUPPET_INBOX_CAP {
                inbox[cur] = *d;
                cur += 1;
            }
        }
        INBOX_COUNT.store(cur as u32, Release);
    });
    INBOX_LOCK.store(false, Release);
}

/// Capture local player ship state and transmit one MTU-safe `X4SA` puppet datagram over the relay socket.
fn publish_local_puppet(tick: u64, local_sector_id: u32) {
    let local_slot = view_points::local_slot_now();
    if local_slot == 0 {
        return;
    }
    let Some(ship_addr) = view_points::player_ship_addr(local_slot) else {
        return;
    };
    let Some(delta) = puppet_sync::capture_entity(ship_addr, local_sector_id, 0.0) else {
        return;
    };
    let mut wire = [0u8; FRAME_OVERHEAD + DELTA_WIRE_BYTES];
    if let Some(len) = puppet_sync::encode_x4sa_frame(
        tick,
        local_slot as u8,
        local_slot as u8,
        0,
        &[delta],
        &mut wire,
    ) {
        crate::core::net::adaptive::wire_send(&wire[..len]);
    }
}

/// Drain staged incoming `X4SA` puppet deltas on the frame thread, look at their ships, and cache them for the
/// comparison at a merge. Writes nothing into the world.
fn drain_puppets() {
    if INBOX_COUNT.load(Acquire) == 0 || !try_lock_inbox() {
        return;
    }
    let mut batch = [PuppetEntityDelta::EMPTY; PUPPET_INBOX_CAP];
    let count = PUPPET_INBOX.with_mut(|inbox| {
        let n = (INBOX_COUNT.load(Relaxed) as usize).min(PUPPET_INBOX_CAP);
        batch[..n].copy_from_slice(&inbox[..n]);
        INBOX_COUNT.store(0, Release);
        n
    });
    INBOX_LOCK.store(false, Release);

    let local_slot = view_points::local_slot_now();
    for d in batch.iter().take(count) {
        let owner_slot = view_points::player_slot_by_rid(d.rid);
        // Never overwrite a player ship that is already inside our own local lockstep bubble.
        if owner_slot != 0 && local_slot != 0 && perf_hooks::satt_in_local_bubble(local_slot, owner_slot) {
            continue;
        }
        LAST_REMOTE_DELTAS.with_mut(|cache| {
            let mut n = (LAST_REMOTE_COUNT.load(Relaxed) as usize).min(PUPPET_INBOX_CAP);
            if let Some(existing) = cache[..n].iter_mut().find(|e| e.rid == d.rid) {
                *existing = *d;
            } else if n < PUPPET_INBOX_CAP {
                cache[n] = *d;
                n += 1;
                LAST_REMOTE_COUNT.store(n as u32, Release);
            }
        });
        if let Some(remote_addr) = view_points::player_ship_addr_by_rid(d.rid) {
            let _ = puppet_sync::apply_puppet_to_entity_banks(remote_addr, d, 0.0, false);
        }
    }
}

/// Compare the cached remote deltas with our own ships when two bubbles merge. Writes nothing into the world.
fn compare_at_merge(local_sector_id: u32) {
    let n = (LAST_REMOTE_COUNT.load(Acquire) as usize).min(PUPPET_INBOX_CAP);
    if n == 0 {
        return;
    }
    let mut auth = [PuppetEntityDelta::EMPTY; PUPPET_INBOX_CAP];
    let mut local = [PuppetEntityDelta::EMPTY; PUPPET_INBOX_CAP];
    let mut count = 0usize;
    LAST_REMOTE_DELTAS.with_mut(|cache| {
        for d in cache.iter().take(n) {
            if d.rid == 0 {
                continue;
            }
            if let Some(addr) = view_points::player_ship_addr_by_rid(d.rid)
                && let Some(cur) = puppet_sync::capture_entity(addr, local_sector_id, 0.0)
            {
                auth[count] = *d;
                local[count] = cur;
                count += 1;
            }
        }
    });
    if count == 0 {
        return;
    }
    let _ = reconcile_sector_on_merge(
        local_sector_id,
        &auth[..count],
        &mut local[..count],
        |rid, target| {
            view_points::player_ship_addr_by_rid(rid).is_some_and(|addr| {
                let outcome = puppet_sync::apply_puppet_to_entity_banks(addr, target, 0.0, false);
                matches!(
                    outcome,
                    puppet_sync::ApplyOutcome::Applied | puppet_sync::ApplyOutcome::ObservedOnly
                )
            })
        },
    );
}

/// Parse a single-digit switch value (`0..=2`), failing closed to `0` when unset or invalid.
pub(super) const fn parse_mode(len: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= MODE_ACTIVE as u8 { digit as u32 } else { MODE_OFF }
}

/// Read and cache `X4MP_BUBBLE_REMERGE` on first use (`0` off default, `1` observe, `2` active).
/// Automatically couples to `MODE_ACTIVE` when `X4MP_SPLIT_ATTENTION=2` is enabled and `X4MP_BUBBLE_REMERGE` is unset.
pub(crate) fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = net::environment_variable(SWITCH_KEY, &mut text);
            let parsed = if len == 0 && perf_hooks::satt_mode() == MODE_ACTIVE {
                MODE_ACTIVE
            } else {
                parse_mode(len, text[0])
            };
            MODE.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Return the cached mode without probing the environment (`0` when unread).
pub(super) fn mode_now() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => MODE_OFF,
        v => v,
    }
}

/// Override the cached mode (`0..=2`; out-of-range values fail closed to `0`).
#[cfg(test)]
pub(super) fn set_mode(value: u32) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    MODE.store(clamped, Release);
}

/// Return `true` when `X4MP_BUBBLE_REMERGE` was explicitly enabled (`1` or `2`).
#[allow(dead_code)]
pub(crate) fn requested() -> bool {
    mode() != MODE_OFF
}

/// Return `true` when Mode 2 (`active`) is enabled and all 4 dual-pinned transient-lane hooks are live.
#[allow(dead_code)]
pub(crate) fn active() -> bool {
    mode() == MODE_ACTIVE && autoid_lane::installed_mask() == autoid_lane::ALL_MASK
}

/// At the session's arm, before the load: the hooks can go in at the first step, or nobody asked for them.
pub(crate) fn prepared() -> bool {
    mode() == MODE_OFF || autoid_lane::prepared()
}

/// The hooks that give IDs from the separate list were asked for and refused in this session, even if a later step
/// got them in: the IDs given between came from X4's list, which the other PCs did not touch.
pub(crate) fn refused() -> bool {
    mode_now() == MODE_ACTIVE && autoid_lane::refused_count() != 0
}

/// Arm all 4 dual-pinned transient-lane hooks lazily once `boot_phase >= 3` and switch is non-zero.
#[allow(dead_code)]
pub(crate) fn ensure_installed() -> bool {
    if mode() == MODE_OFF {
        return true;
    }
    if autoid_lane::installed_mask() == autoid_lane::ALL_MASK {
        return true;
    }
    if gate::boot_phase() < 3 {
        return false;
    }
    autoid_lane::install()
}

/// Advance the bubble re-merge bridge at one admitted simulation step (`tick`) with sector boot-guarding.
/// Blocks false `T+2` boot splits while `tick < MIN_SETTLED_TICK` or sector IDs are unresolved (`0` / `-1`).
#[allow(dead_code)]
pub(crate) fn on_step_sectors(
    tick: u64,
    local_sector_id: u32,
    remote_sector_id: u32,
    split_active: bool,
    merges_this_tick: u32,
) {
    let m = mode_now();
    if m == MODE_OFF || tick == 0 {
        return;
    }
    if LAST_TICK.swap(tick, Relaxed) == tick {
        return;
    }
    let satt_on = perf_hooks::satt_mode() == MODE_ACTIVE;
    let settled = can_engage_split(tick, local_sector_id, remote_sector_id);
    if is_settled_sector(local_sector_id) {
        autoid_lane::set_sector_bucket((local_sector_id & 0xff) as u8);
    }
    let active_split = split_active && satt_on && settled;
    let was_split = PREV_SPLIT_ACTIVE.swap(active_split, Release);
    let merged_now = settled && (merges_this_tick != 0 || (was_split && !active_split));
    if merged_now {
        MERGE_GRACE_TICKS.store(15, Release);
    }
    let grace = MERGE_GRACE_TICKS.load(Acquire);
    let routing_on = active_split || (satt_on && settled && grace > 0);
    if !merged_now && grace > 0 {
        MERGE_GRACE_TICKS.store(grace - 1, Release);
    }
    autoid_lane::set_split_active(routing_on);
    if !ship_frames(m) {
        return;
    }
    if active_split {
        // Send this player's ship every 2 steps and look at the frames that came.
        if tick & 1 == 0 {
            publish_local_puppet(tick, local_sector_id);
        }
        drain_puppets();
    }
    if merged_now {
        PENDING_MERGES.fetch_add(merges_this_tick.max(1), Relaxed);
        // Drop any stale pre-merge inbox frames and only reconcile deltas matching our merged sector.
        if try_lock_inbox() {
            INBOX_COUNT.store(0, Release);
            INBOX_LOCK.store(false, Release);
        }
        compare_at_merge(local_sector_id);
        LAST_REMOTE_COUNT.store(0, Release);
    }
}

/// Record the live `(local_sector_id, remote_sector_id)` latched by `view_points` for boot-safe split gating.
pub(crate) fn note_live_sectors(local_sector_id: u32, remote_sector_id: u32) {
    LIVE_LOCAL_SECTOR.store(local_sector_id, Relaxed);
    LIVE_REMOTE_SECTOR.store(remote_sector_id, Relaxed);
}

/// Advance the bubble re-merge bridge at one admitted simulation step (`tick`), using live sectors when known.
#[allow(dead_code)]
pub(crate) fn on_step(tick: u64, split_active: bool, merges_this_tick: u32) {
    let local_sec = LIVE_LOCAL_SECTOR.load(Relaxed);
    let remote_sec = LIVE_REMOTE_SECTOR.load(Relaxed);
    if local_sec != 0 || remote_sec != 0 {
        on_step_sectors(tick, local_sec, remote_sec, split_active, merges_this_tick);
    } else {
        on_step_sectors(tick, 1, 2, split_active, merges_this_tick);
    }
}

/// Register a bidirectional `authority_rid <-> local_rid` link in the runtime orphan map.
#[allow(dead_code)]
pub(crate) fn register_orphan_link(authority_rid: u64, local_rid: u64) -> Option<u32> {
    ORPHAN_MAP.with_mut(|m| m[0].insert(authority_rid, local_rid))
}

/// Reconcile one merging sector in place using the runtime `OrphanRidMap` and bounded 2-round Merkle check.
#[allow(dead_code)]
pub(crate) fn reconcile_sector_on_merge<F>(
    sector_id: u32,
    authority_entities: &[puppet_sync::PuppetEntityDelta],
    local_entities: &mut [puppet_sync::PuppetEntityDelta],
    on_patch: F,
) -> MergeOutcome
where
    F: FnMut(u64, &puppet_sync::PuppetEntityDelta) -> bool,
{
    let outcome = ORPHAN_MAP.with_mut(|m| {
        sector_heal::reconcile_merge_sector(
            sector_id,
            authority_entities,
            local_entities,
            &mut m[0],
            on_patch,
        )
    });
    let pending = PENDING_MERGES.load(Relaxed);
    if pending > 0 {
        PENDING_MERGES.store(pending - 1, Relaxed);
    }
    outcome
}

/// Restore all installed dual-pinned hooks and reset runtime state and telemetry cleanly at gate stop.
pub(crate) fn restore() -> bool {
    let ok = autoid_lane::remove();
    autoid_lane::reset_stats();
    puppet_sync::reset_stats();
    sector_heal::reset_stats();
    ORPHAN_MAP.with_mut(|m| m[0].clear());
    INBOX_COUNT.store(0, Release);
    LAST_REMOTE_COUNT.store(0, Release);
    INBOX_LOCK.store(false, Release);
    MERGE_GRACE_TICKS.store(0, Release);
    PREV_SPLIT_ACTIVE.store(false, Release);
    LAST_TICK.store(0, Relaxed);
    PENDING_MERGES.store(0, Relaxed);
    LIVE_LOCAL_SECTOR.store(0, Relaxed);
    LIVE_REMOTE_SECTOR.store(0, Relaxed);
    MODE.store(MODE_OFF, Release);
    ok
}

/// Append compact `brm_*` telemetry fields to the `BACKGROUND` status row; emits `0` bytes when off.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = mode_now();
    if m == MODE_OFF && autoid_lane::installed_mask() == 0 && autoid_lane::refused_count() == 0 {
        return;
    }
    row.uint("brm_mode", m);
    row.u64("brm_lane_routed", autoid_lane::lane_routed());
    row.u64("brm_lane_missed", autoid_lane::lane_missed());
    row.u64("brm_puppets_cap", puppet_sync::puppets_captured());
    row.u64("brm_puppets_app", puppet_sync::puppets_applied());
    row.u64("brm_merges_healed", sector_heal::merges_healed());
    row.u64("brm_orphans_mapped", sector_heal::orphans_mapped());
    row.u64("brm_escalated", sector_heal::escalated());
}
