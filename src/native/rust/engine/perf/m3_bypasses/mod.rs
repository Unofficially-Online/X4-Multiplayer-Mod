//! Dual-pinned Wave-3 Large-Battle & Busy-Station X4 bypasses (`X4MP_SEARCH_BYPASS=0|1|2`,
//! `X4MP_SCRIPT_BYPASS=0|1|2`, both default `2` active; `=0` turns off). Intercepts `U::Zone::ContainsPosition` (`0x83b710`),
//! `U::FactionClass::HasLicence` (`0x9dd220`), `U::TurretManager::UpdateWeaponMode` (`0x4ef380`), and
//! `Scripts::Value::Less` (`0xcca610`) after boot arming (`boot_phase == 3`) with zero pin/hook conflicts.
pub(crate) mod cache;
pub(crate) mod dispatch;
pub(crate) mod sites;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Release},
};

use x4::{Row, gate, net};

use crate::perf::ab::{self, Change};
use crate::perf::v3_cuts;

use sites::{
    IDX_HAS_LICENCE, IDX_TURRET_UPDATE_MODE, IDX_VALUE_LESS, IDX_ZONE_CONTAINS, SCRIPT_MASK, SEARCH_MASK,
};

/// Environment switch key for spatial & station query bypasses (`0` off, `1` verify, `2` active default).
const SEARCH_SWITCH_KEY: &CStr = c"X4MP_SEARCH_BYPASS";
/// Environment switch key for battle turret & script comparison bypasses (`0` off, `1` verify, `2` active default).
const SCRIPT_SWITCH_KEY: &CStr = c"X4MP_SCRIPT_BYPASS";
/// Default mode when either Wave-3 bypass switch is unset (`2` active).
const DEFAULT_MODE: u32 = 2;
/// Sentinel before an environment switch has been read.
const UNREAD: u32 = u32::MAX;
/// Cached `X4MP_SEARCH_BYPASS` mode (`0`, `1`, `2`, or `UNREAD`).
static SEARCH_MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Cached `X4MP_SCRIPT_BYPASS` mode (`0`, `1`, `2`, or `UNREAD`).
static SCRIPT_MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Parse a single-digit switch value (`0..=2`), defaulting to `DEFAULT_MODE` (`2`) when unset and failing
/// closed to `0` on invalid non-empty input.
pub(super) fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 0 {
        return DEFAULT_MODE;
    }
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= 2 { u32::from(digit) } else { 0 }
}

/// Read one switch once from the environment and cache its parsed mode (`2` default).
fn read_switch(slot: &AtomicU32, key: &CStr) -> u32 {
    let cached = slot.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 4];
    let len = net::environment_variable(key, &mut text);
    let parsed = parse_mode(len, text[0]);
    slot.store(parsed, Release);
    parsed
}

/// Read `X4MP_SEARCH_BYPASS` once from the environment (`2` default).
pub(crate) fn search_mode() -> u32 {
    read_switch(&SEARCH_MODE, SEARCH_SWITCH_KEY)
}

/// Read `X4MP_SCRIPT_BYPASS` once from the environment (`2` default).
pub(crate) fn script_mode() -> u32 {
    // X4MP_V3_CUTS part 1: never put in.
    if v3_cuts::hooks_out() {
        SCRIPT_MODE.store(0, Release);
        return 0;
    }
    read_switch(&SCRIPT_MODE, SCRIPT_SWITCH_KEY)
}

/// Return the cached `X4MP_SEARCH_BYPASS` mode without probing the environment (`0` when unread).
pub(super) fn search_mode_now() -> u32 {
    match SEARCH_MODE.load(Acquire) {
        UNREAD => 0,
        _ if !ab::on(Change::Search) => 0,
        v => v,
    }
}

/// Return the cached `X4MP_SCRIPT_BYPASS` mode without probing the environment (`0` when unread).
pub(super) fn script_mode_now() -> u32 {
    match SCRIPT_MODE.load(Acquire) {
        UNREAD => 0,
        _ if !ab::on(Change::Script) => 0,
        v => v,
    }
}

/// Compute the bitmask of sites requested by `(search_mode, script_mode)`.
pub(super) const fn desired_mask(s_mode: u32, x_mode: u32) -> u32 {
    (if s_mode != 0 { SEARCH_MASK } else { 0 }) | (if x_mode != 0 { SCRIPT_MASK } else { 0 })
}

/// Return `true` when either `X4MP_SEARCH_BYPASS` or `X4MP_SCRIPT_BYPASS` was explicitly enabled.
pub(crate) fn requested() -> bool {
    search_mode() != 0 || script_mode() != 0
}

/// Advance the per-tick deterministic cache boundary at the start of an admitted simulation step.
#[allow(dead_code)]
pub(crate) fn on_step(tick: u64) {
    if search_mode_now() != 0 || script_mode_now() != 0 {
        cache::CACHE.on_step(tick);
    }
}

/// Explicitly invalidate all per-tick cached query entries in O(1) after a state mutation.
#[allow(dead_code)]
pub(crate) fn invalidate() {
    cache::CACHE.invalidate();
}

/// Explicitly invalidate cached zone/spatial entries in O(1) at a simulation phase boundary.
#[allow(dead_code)]
pub(crate) fn invalidate_zone_cache() {
    cache::CACHE.invalidate();
}

/// Install all requested dual-pinned M3 sites once `boot_phase == 3`.
#[allow(dead_code)]
pub(crate) fn install() -> bool {
    let want = desired_mask(search_mode(), script_mode());
    if want == 0 || gate::boot_phase() < 3 {
        return true;
    }
    sites::install_mask(want)
}

/// Single-branch fast check called on admitted ticks to arm lazily once `boot_phase == 3`.
#[allow(dead_code)]
pub(crate) fn ensure_installed() -> bool {
    let want = desired_mask(search_mode(), script_mode());
    if want == 0 || sites::mask_installed(want) {
        return true;
    }
    if gate::boot_phase() < 3 {
        return false;
    }
    sites::install_mask(want)
}

/// Return `true` when at least one M3 switch is in Mode 2 (`active`) and its sites are installed.
#[allow(dead_code)]
pub(crate) fn active() -> bool {
    let s = search_mode();
    let x = script_mode();
    let want = desired_mask(s, x);
    want != 0 && (s == 2 || x == 2) && sites::mask_installed(want)
}

/// Restore all installed M3 bypass hooks, invalidate the cache, and reset counters cleanly at gate stop.
pub(crate) fn restore() -> bool {
    cache::CACHE.reset();
    dispatch::reset();
    sites::remove()
}

/// Append compact `m3b_*` telemetry fields to the `BACKGROUND` or `PERF_W2` status row for `(sm, xm)`.
pub(super) fn fields_with_modes(row: &mut Row<'_>, sm: u32, xm: u32) {
    if sm == 0 && xm == 0 && sites::installed_mask() == 0 && sites::refused_count() == 0 {
        return;
    }
    row.u64("m3b_smode", u64::from(sm));
    row.u64("m3b_xmode", u64::from(xm));
    row.u64("m3b_mask", u64::from(sites::installed_mask()));
    row.u64("m3b_refused", sites::refused_count());
    row.u64("m3b_z_calls", dispatch::site_calls(IDX_ZONE_CONTAINS));
    row.u64("m3b_l_calls", dispatch::site_calls(IDX_HAS_LICENCE));
    row.u64("m3b_t_calls", dispatch::site_calls(IDX_TURRET_UPDATE_MODE));
    row.u64("m3b_v_calls", dispatch::site_calls(IDX_VALUE_LESS));
    row.u64("m3b_hits", dispatch::hits_total());
    row.u64("m3b_misses", dispatch::misses_total());
    row.u64("m3b_saved", dispatch::saved_total());
    let checked = dispatch::verify_checked();
    let diffs = dispatch::verify_diffs();
    if sm == 1 || xm == 1 || checked != 0 || diffs != 0 {
        row.u64("m3b_v_checked", checked);
        row.u64("m3b_v_diffs", diffs);
    }
}

/// Append compact `m3b_*` telemetry fields to the `BACKGROUND` or `PERF_W2` status row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    fields_with_modes(row, search_mode_now(), script_mode_now());
}
