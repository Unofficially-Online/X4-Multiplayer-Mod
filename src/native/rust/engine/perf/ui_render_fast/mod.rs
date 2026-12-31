//! Fast paths inside `UI::CUIController::Render` (`X4MP_UI_RENDER_FAST`: `0` or unset = off default,
//! `1` = compare-only against X4, `2` = active).
//!
//! Per-PC only (never world state, never touches simulation): every path returns X4's exact answer and can
//! toggle between steps under `X4MP_AB=t23s` with `X4MP_AB_OF=ui_render_fast`.
//! - Part (a) (`asset_lookup`): O(1) incremental hash index in front of `AssetManager`'s type-4 linear scan
//!   (`0xfef2f0`, 5 `call rel32` sites).
//! - Part (b) (`z_sort`): direct `node + 0x100` z-translation comparator in `AnarkRenderEngine::vfunc29`'s
//!   `qsort` (`0x13af6bb`).
//! - Part (c) (`type_checks`): closed 5-vtable checks in front of `__RTDynamicCast` (`0x19efb18`, 7 sites).
mod asset_lookup;
mod type_checks;
mod z_sort;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Row, os};

use super::ab::{self, Change};
use super::switches;

/// Environment switch name (per-PC only).
const SWITCH: &CStr = c"X4MP_UI_RENDER_FAST";
/// Switch has not been read yet.
const UNREAD: u32 = u32::MAX;
/// Cached switch mode: `0` off, `1` compare-only, `2` on.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Armed parts bitmask (`1` = part a, `2` = part b, `4` = part c).
static ARMED: AtomicU32 = AtomicU32::new(0);
/// Whether one-time arming was already attempted for the current session.
static TRIED: AtomicU32 = AtomicU32::new(0);

/// Mode: compare-only (X4's answer is always returned; our answer is checked against it).
pub(super) const COMPARE: u32 = 1;
/// Mode: fast path active (falls back to X4 when `X4MP_AB` switches `ui_render_fast` off).
pub(super) const FAST: u32 = 2;

/// Timed calls to `UI::CUIController::Render` (`x4_render(1, ...)` in `pipe_hud::cameras`).
static RENDER_CALLS: AtomicU64 = AtomicU64::new(0);
/// Total `UI::CUIController::Render` own time on `os::now_ns()`, nanoseconds.
static RENDER_NS: AtomicU64 = AtomicU64::new(0);

/// Parse the `X4MP_UI_RENDER_FAST` environment text (`"1"` compare, `"2"` on, anything else off).
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARE,
        b"2" => FAST,
        _ => 0,
    }
}

/// Cached switch mode (`0` off, `1` compare, `2` on).
pub(super) fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 4];
    let used = switches::setting(SWITCH, &mut text) as usize;
    let read = mode_of(text.get(..used).unwrap_or(&[]));
    MODE.store(read, Release);
    read
}

/// Effective mode for the current call: `0` off/AB-off, `1` compare, `2` fast.
#[inline(always)]
pub(super) fn active_mode() -> u32 {
    match mode() {
        COMPARE => COMPARE,
        FAST if ab::on(Change::UiRenderFast) => FAST,
        _ => 0,
    }
}

/// Whether `X4MP_UI_RENDER_FAST` is enabled (`1` or `2`).
#[inline]
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Time `UI::CUIController::Render` when `X4MP_UI_RENDER_FAST` is enabled (`pipe_hud::cameras`).
#[inline]
pub(crate) fn time_ui_render(call: impl FnOnce() -> usize) -> usize {
    if !requested() {
        return call();
    }
    let start = os::now_ns();
    let answer = call();
    let elapsed = os::now_ns().saturating_sub(start);
    RENDER_CALLS.fetch_add(1, Relaxed);
    RENDER_NS.fetch_add(elapsed, Relaxed);
    answer
}

/// Arm enabled parts once on the frame thread once `boot_phase == 3` and `tick > 0`.
pub(crate) fn step_begin() {
    if !requested() || TRIED.load(Relaxed) != 0 {
        return;
    }
    TRIED.store(1, Relaxed);
    let mut mask = 0u32;
    if asset_lookup::arm() {
        mask |= 1;
    }
    if z_sort::arm() {
        mask |= 2;
    }
    if type_checks::arm() {
        mask |= 4;
    }
    ARMED.store(mask, Release);
}

/// Restore every installed call site at the gate's stop; false if any site stayed armed.
pub(crate) fn restore() -> bool {
    TRIED.store(0, Relaxed);
    ARMED.store(0, Release);
    let mut ok = asset_lookup::restore();
    ok &= z_sort::restore();
    ok &= type_checks::restore();
    ok
}

/// Emit `uir_*` counters into the `PERF_ENGINE` status row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("uir", mode());
    row.uint("uir_armed", ARMED.load(Relaxed));
    row.u64("uir_render_n", RENDER_CALLS.load(Relaxed));
    row.u64("uir_render_ns", RENDER_NS.load(Relaxed));
    asset_lookup::fields(row);
    z_sort::fields(row);
    type_checks::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only `"1"` and `"2"` enable the switch; empty, `"0"`, or malformed values stay off.
    #[test]
    fn switch_parsing_defaults_off() {
        assert_eq!(mode_of(b""), 0);
        assert_eq!(mode_of(b"0"), 0);
        assert_eq!(mode_of(b"1"), COMPARE);
        assert_eq!(mode_of(b"2"), FAST);
        assert_eq!(mode_of(b"3"), 0);
        assert_eq!(mode_of(b"12"), 0);
    }

    /// Off by default: `step_begin` and `restore` touch nothing and keep counters at zero.
    #[test]
    fn off_state_is_noop() {
        assert!(!requested());
        step_begin();
        assert_eq!(time_ui_render(|| 42), 42);
        assert!(restore());
        assert_eq!((ARMED.load(Relaxed), RENDER_CALLS.load(Relaxed), RENDER_NS.load(Relaxed)), (0, 0, 0));
    }
}
