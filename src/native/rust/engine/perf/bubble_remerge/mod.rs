//! Live Seamless Bubble Re-Merge Bridge (`X4MP_BUBBLE_REMERGE=0|1|2`, default `0` OFF).
//! Pairs with `X4MP_SPLIT_ATTENTION=2`: isolates high-attention transient `AutoIDMap` allocations,
//! syncs live `X4SA` puppet deltas, and converges sectors in place via 2-round Merkle reconciliation.

pub(crate) mod autoid_lane;
#[allow(dead_code)]
pub(crate) mod puppet_sync;
#[allow(dead_code)]
pub(crate) mod sector_heal;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, gate, net, perf_hooks};

use sector_heal::{DEFAULT_ORPHAN_MAP_CAP, MergeOutcome, OrphanRidMap};

/// Environment variable controlling the seamless bubble re-merge bridge (`0` off, `1` observe, `2` active).
pub(crate) const SWITCH_KEY: &CStr = c"X4MP_BUBBLE_REMERGE";
/// Mode `0`: disabled (default; zero hooks installed, zero telemetry bytes emitted).
pub(crate) const MODE_OFF: u32 = 0;
/// Mode `1`: shadow-observe transient `AutoIDMap` shifts, puppet capture, and merge diffs without mutating X4.
pub(crate) const MODE_OBSERVE: u32 = 1;
/// Mode `2`: active transient-lane isolation, live `X4SA` puppet apply, and in-place Merkle merge convergence.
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

/// Parse a single-digit switch value (`0..=2`), failing closed to `0` when unset or invalid.
pub(super) const fn parse_mode(len: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= MODE_ACTIVE as u8 { digit as u32 } else { MODE_OFF }
}

/// Read and cache `X4MP_BUBBLE_REMERGE` on first use (`0` off default, `1` observe, `2` active).
pub(crate) fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = net::environment_variable(SWITCH_KEY, &mut text);
            let parsed = parse_mode(len, text[0]);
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
    autoid_lane::set_split_active(split_active && satt_on && settled);
    if settled && merges_this_tick != 0 {
        PENDING_MERGES.fetch_add(merges_this_tick, Relaxed);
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
    row.u64("brm_puppets_cap", puppet_sync::puppets_captured());
    row.u64("brm_puppets_app", puppet_sync::puppets_applied());
    row.u64("brm_merges_healed", sector_heal::merges_healed());
    row.u64("brm_orphans_mapped", sector_heal::orphans_mapped());
    row.u64("brm_escalated", sector_heal::escalated());
}
