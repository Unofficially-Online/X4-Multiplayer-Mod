//! Camera Walk Stage 1 (`X4MP_CAM_CULL`: `0` or unset = off default, `1` = compare-only against X4's live
//! bucket scan recording first 8 pointer/order diffs, `2` = active).
//!
//! Per-PC presentation-only (zero simulation state; safe under `X4MP_AB=t23s` with `X4MP_AB_OF=cam_cull`).
//! `=1` holds each list against what X4's own iterators give in that call (`scan::x4_list`; `cc_x4` counts them,
//! `cc_x4_no` those that could not be), not against a scan of ours. The list stays held while X4 walks: `cc_late`
//! counts the walks, X4's in `=1` and ours in `=2`, during which another thread changed the parent's children;
//! behind such a change each child is looked up in the parent again before it is read (`cc_gone`: it had left).
//! Caches direct-child lists per parent, invalidated on add/remove via `perf::parent_door`
//! (`Component::ChangeParent` `0x3d7010`) — never by time — with `RUNTIME_ID` ABA checks and live operational
//! state (`[child + 0x68] == 0`) evaluation so wrecks, construction finishes, loadouts, and effects update on
//! the exact same picture. All caches are cleared on Resync, non-consecutive step jump, and gate stop.
//! - Commit 1 (`distant`): `Station::vfunc694` (`0x7ff7f0`) and `Zone::vfunc694` (`0x842420`).
//! - Commit 2 (`weapons`): `Ship::vfunc695` (`0x7d4ab0`) and `Defensible::vfunc695` (`0x4d50f0`).
//! - Commit 3 (`effects`): `Positional::vfunc695 + 9` (`0x751dc9`, `0x2a` `EffectObject` presence).
//! - Commit 4 (`docks`): `WalkableModule::vfunc695` (`0x80e440`, `0x28` `DockingBay` list).
//! - Commit 5 (`beams`): `Weapon_iter_0b` (`0x8688b0`, `0x0b` bullets) + `Component::Cleanup` (`0x3d25b0`).
mod beams;
mod cache;
mod distant;
mod docks;
mod effects;
mod scan;
mod stats;
mod weapons;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Address, Row};

use super::ab::{self, Change};
use super::{parent_door, pipe_hud, switches};

/// Environment switch name (per-PC only).
const SWITCH: &CStr = c"X4MP_CAM_CULL";
/// Unread sentinel.
const UNREAD: u32 = u32::MAX;
/// Cached switch mode (`0` off, `1` compare, `2` active).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Whether one-time arming was attempted this session.
static TRIED: AtomicU32 = AtomicU32::new(0);
/// Armed bitmask (`1` distant, `2` weapons 0x6b, `4` effects 0x2a, `8` docks 0x28, `16` beams 0x0b).
static ARMED: AtomicU32 = AtomicU32::new(0);
/// True while any `cam_cull` cache is live and must receive `CHANGE_PARENT` invalidations.
static LISTENING: AtomicBool = AtomicBool::new(false);
/// Last step seen by `step_begin` (non-consecutive jump triggers `forget()`).
static LAST_STEP: AtomicU64 = AtomicU64::new(0);

/// Compare-only mode: X4's walk runs untouched; cached pointer set & order are verified against live scan.
pub(super) const COMPARE: u32 = 1;
/// Active mode: uses cached lists with 1-in-1024 spot checks and fail-closed latch on any mismatch.
pub(super) const FAST: u32 = 2;
/// Spot-check mask in active mode (1 in 1024 calls).
pub(super) const SPOT_MASK: u64 = 1023;

/// Parse `X4MP_CAM_CULL` text (`"1"` compare, `"2"` active, else off).
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARE,
        b"2" => FAST,
        _ => 0,
    }
}

/// Cached switch mode.
fn mode() -> u32 {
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

/// Whether `X4MP_CAM_CULL` is enabled (`1` or `2`).
#[inline]
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Fast check called by `perf::parent_door` before notifying `cam_cull`.
#[inline(always)]
pub(crate) fn listening() -> bool {
    LISTENING.load(Relaxed)
}

/// Current step number for diff reporting.
#[inline(always)]
pub(super) fn current_step() -> u64 {
    LAST_STEP.load(Relaxed)
}

/// Effective mode for the current walk call (`0` if off, AB-off, or latched wrong in active mode).
#[inline(always)]
pub(super) fn active_mode() -> u32 {
    match mode() {
        COMPARE => COMPARE,
        FAST if ab::on(Change::CamCull) && !cache::wrong() => FAST,
        _ => 0,
    }
}

/// Frame thread between steps: arm hooks once, clear caches on Resync/jump, trim crowded tables.
pub(crate) fn step_begin(tick: u64) {
    if !requested() {
        return;
    }
    stats::roll_up();
    let last = LAST_STEP.swap(tick, Relaxed);
    if last != 0 && tick != last && tick != last.wrapping_add(1) {
        forget_all();
    } else {
        distant::trim_if_crowded();
        weapons::trim_if_crowded();
        effects::trim_if_crowded();
        docks::trim_if_crowded();
        beams::trim_if_crowded();
    }
    if TRIED.load(Relaxed) != 0 {
        return;
    }
    TRIED.store(1, Relaxed);
    pipe_hud::join_now();
    if !parent_door::ensure() {
        return;
    }
    // told from before the first hook: a list made while the others go in must not miss a change
    LISTENING.store(true, Release);
    let mut mask = 0u32;
    if distant::arm() {
        mask |= 1;
    }
    if weapons::arm() {
        mask |= 2;
    }
    if effects::arm() {
        mask |= 4;
    }
    if docks::arm() {
        mask |= 8;
    }
    if beams::arm() {
        mask |= 16;
    }
    if mask == 0 {
        LISTENING.store(false, Release);
    }
    ARMED.store(mask, Release);
}

/// Wait-free notification from `perf::parent_door` when `parent` gains or loses a direct child.
#[inline]
pub(crate) fn on_parent_change(parent: Address) {
    let key = parent.value();
    if key == 0 {
        return;
    }
    let _ = stats::inc(stats::Metric::Invals);
    distant::invalidate(key);
    weapons::invalidate(key);
    effects::invalidate(key);
    docks::invalidate(key);
    beams::invalidate_parent(parent);
}

/// Clear all cached lists (frame thread only: Resync / save load / gate stop).
fn forget_all() {
    distant::forget();
    weapons::forget();
    effects::forget();
    docks::forget();
    beams::forget();
}

/// Gate stop: restore every installed hook and discard every cached list.
pub(crate) fn restore() -> bool {
    LISTENING.store(false, Release);
    if TRIED.swap(0, Relaxed) == 0 {
        return true;
    }
    ARMED.store(0, Release);
    LAST_STEP.store(0, Relaxed);
    let mut ok = distant::restore();
    ok &= weapons::restore();
    ok &= effects::restore();
    ok &= docks::restore();
    ok &= beams::restore();
    forget_all();
    ok
}

/// Emit `cc_*` telemetry into `PERF_ENGINE` when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("cc", mode());
    row.uint("cc_armed", ARMED.load(Relaxed));
    row.u64("cc_inval", stats::total(stats::Metric::Invals));
    row.u64("cc_wrong", cache::wrong_total());
    row.u64("cc_late", stats::total(stats::Metric::Late));
    let (first, last) = cache::late_steps();
    row.u64("cc_late_first", first);
    row.u64("cc_late_last", last);
    row.u64("cc_gone", stats::total(stats::Metric::Gone));
    let (swept, deferred) = cache::crowded_sweeps();
    row.u64("cc_sweep", swept);
    row.u64("cc_sweep_wait", deferred);
    let (held, not_held) = scan::held();
    row.u64("cc_x4", held);
    row.u64("cc_x4_no", not_held);
    distant::fields(row);
    weapons::fields(row);
    effects::fields(row);
    docks::fields(row);
    beams::fields(row);
    cache::emit_diffs(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Switch defaults off; only `"1"` and `"2"` enable it.
    #[test]
    fn switch_defaults_off() {
        assert_eq!(mode_of(b""), 0);
        assert_eq!(mode_of(b"0"), 0);
        assert_eq!(mode_of(b"1"), COMPARE);
        assert_eq!(mode_of(b"2"), FAST);
        assert_eq!(mode_of(b"3"), 0);
    }

    /// Off by default: `step_begin` and `restore` touch nothing.
    #[test]
    fn off_state_touches_nothing() {
        assert!(!requested());
        step_begin(1);
        assert!(!listening());
        assert!(restore());
        assert_eq!((ARMED.load(Relaxed), stats::total(stats::Metric::Invals)), (0, 0));
    }
}
