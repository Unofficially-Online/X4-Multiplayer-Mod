//! Dual-pinned `SimStore[2]` in-place X4 bypasses (`X4MP_SIM_BYPASS=0|1|2`, default `2` active).
//! Intercepts `U::Weapon::Move` (`0x8132d0`), `U::Bullet::UpdateFlight` (`0xd4f240`), and
//! `U::Positional::Move` (`0x748120`) after boot arming (`boot_phase == 3`) with zero conflict against
//! `weapon`, `bullet`, `bullet_cadence`, or `hit_native`.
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

use sites::{IDX_BULLET_UPDATE_FLIGHT, IDX_POSITIONAL_MOVE, IDX_WEAPON_MOVE};

/// Environment switch key (`0` off, `1` verify, `2` active default when unset).
const SWITCH_KEY: &CStr = c"X4MP_SIM_BYPASS";
/// Sentinel before `X4MP_SIM_BYPASS` has been read from the environment.
const UNREAD: u32 = u32::MAX;
/// Cached switch mode (`0`, `1`, `2`, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Parse `X4MP_SIM_BYPASS`: defaults to `2` (active) when unset (`len == 0`), accepts `0..=2`,
/// and fails closed (`0`) on invalid values.
pub(super) fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 0 {
        return 2;
    }
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= 2 { u32::from(digit) } else { 0 }
}

/// Read `X4MP_SIM_BYPASS` once from the environment (`2` default unless explicitly set to `0`/`1`).
pub(crate) fn mode() -> u32 {
    let cached = MODE.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 4];
    let len = net::environment_variable(SWITCH_KEY, &mut text);
    // X4MP_V3_CUTS part 1: never put in, so X4's own functions run without a detour.
    let parsed = if v3_cuts::hooks_out() { 0 } else { parse_mode(len, text[0]) };
    MODE.store(parsed, Release);
    parsed
}

/// Return the cached mode without probing the environment (`0` when unread).
pub(super) fn mode_now() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => 0,
        _ if !ab::on(Change::Move) => 0,
        v => v,
    }
}

/// Return `true` when `X4MP_SIM_BYPASS` was explicitly enabled (`1` or `2`).
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Install all 3 dual-pinned sites once `boot_phase == 3` (after `weapon`/`bullet_cadence` arming).
#[allow(dead_code)]
pub(crate) fn install() -> bool {
    if mode() == 0 {
        return true;
    }
    if gate::boot_phase() < 3 {
        return true;
    }
    sites::install()
}

/// Single-branch fast check called on admitted ticks to arm lazily once `boot_phase == 3`.
pub(crate) fn ensure_installed() -> bool {
    let m = mode();
    if m == 0 || sites::all_installed() {
        return true;
    }
    if gate::boot_phase() < 3 {
        return false;
    }
    sites::install()
}

/// Return `true` only when `X4MP_SIM_BYPASS=2` and all 3 verified hooks are installed.
#[allow(dead_code)]
pub(crate) fn active() -> bool {
    mode() == 2 && sites::all_installed()
}

/// Restore all installed bypass hooks and reset counters cleanly at gate stop.
pub(crate) fn restore() -> bool {
    dispatch::reset();
    sites::remove()
}

/// Append compact `m2b_*` telemetry fields to the `BACKGROUND` status row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    fields_with_mode(row, mode_now());
}

/// [`fields`] for a given mode: a test names it, whatever a test beside it reads from the environment.
pub(super) fn fields_with_mode(row: &mut Row<'_>, m: u32) {
    if m == 0 && sites::installed_mask() == 0 && sites::refused_count() == 0 {
        return;
    }
    row.u64("m2b_mode", u64::from(m));
    row.u64("m2b_mask", u64::from(sites::installed_mask()));
    row.u64("m2b_refused", sites::refused_count());
    row.u64("m2b_w_calls", dispatch::site_calls(IDX_WEAPON_MOVE));
    row.u64("m2b_b_calls", dispatch::site_calls(IDX_BULLET_UPDATE_FLIGHT));
    row.u64("m2b_p_calls", dispatch::site_calls(IDX_POSITIONAL_MOVE));
    row.u64("m2b_bypassed", dispatch::bypassed_total());
    row.u64("m2b_b_skip", dispatch::site_bypassed(IDX_BULLET_UPDATE_FLIGHT));
    row.u64("m2b_w_skip", dispatch::site_bypassed(IDX_WEAPON_MOVE));
    row.u64("m2b_p_skip", dispatch::site_bypassed(IDX_POSITIONAL_MOVE));
    let nleaf = dispatch::positional_nonleaf_bypassed();
    if nleaf != 0 {
        row.u64("m2b_p_nleaf", nleaf);
        row.u64("m2b_p_inl", dispatch::positional_inline_leaves());
    }
    let checked = dispatch::verify_checked();
    let diffs = dispatch::verify_diffs();
    if m == 1 || checked != 0 || diffs != 0 {
        row.u64("m2b_v_checked", checked);
        row.u64("m2b_v_diffs", diffs);
    }
}
