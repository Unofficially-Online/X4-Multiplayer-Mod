//! Live dual-pinned wiring for `X4MP_OOS_STRIDE`, `X4MP_OOS_SHARD`, `X4MP_AI_BUDGET`, and `X4MP_SPIKE_LOG`.
//! `X4MP_AI_BUDGET` defaults ON (`2`, 160 OOS wakes/tick; `=0` disables); installs lazily at `boot_phase == 3` with zero pin conflicts.
pub(crate) mod dispatch;
pub(crate) mod given_back;
#[cfg(test)]
mod given_back_tests;
pub(crate) mod sites;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Release},
};

use x4::{Row, gate, net};

use super::sector_owner;
use sites::{AI_BUDGET_MASK, COUNTED_MASK, GIVEN_BACK_MASK, OOS_MASK, SPIKE_MASK};

/// Environment switch for the 14-bucket spike logger (`0` off default, `1` = 25 ms, `5..=10000` = custom ms).
const SPIKE_SWITCH_KEY: &CStr = c"X4MP_SPIKE_LOG";
/// Environment switch for deterministic OOS AI wake budgeting (`0` off, `1` observe 160, `2` active 160 default, `20..=2000` active `<N>`).
const AI_BUDGET_SWITCH_KEY: &CStr = c"X4MP_AI_BUDGET";
/// Default spike threshold in microseconds when `X4MP_SPIKE_LOG=1` (`25 ms`).
pub(super) const DEFAULT_SPIKE_THRESHOLD_US: u64 = 25_000;
/// Minimum custom millisecond threshold accepted by `X4MP_SPIKE_LOG`.
const MIN_SPIKE_MS: u64 = 5;
/// Maximum custom millisecond threshold accepted by `X4MP_SPIKE_LOG`.
const MAX_SPIKE_MS: u64 = 10_000;
/// Default per-tick OOS AI wake budget when `X4MP_AI_BUDGET=1` or `2`.
pub(super) const DEFAULT_AI_BUDGET: usize = 160;
/// Minimum custom per-tick OOS wake budget accepted by `X4MP_AI_BUDGET=<N>`.
const MIN_AI_BUDGET: usize = 20;
/// Maximum custom per-tick OOS wake budget accepted by `X4MP_AI_BUDGET=<N>`.
const MAX_AI_BUDGET: usize = 2_000;
/// Sentinel stored before `X4MP_SPIKE_LOG` has been read from the environment.
const UNREAD_U64: u64 = u64::MAX;
/// Sentinel stored before `X4MP_AI_BUDGET` has been read from the environment.
const UNREAD_U32: u32 = u32::MAX;

/// Cached spike-log threshold in microseconds (`0` off default, `UNREAD_U64` until first query).
static SPIKE_THRESHOLD_US: AtomicU64 = AtomicU64::new(UNREAD_U64);
/// Cached `X4MP_AI_BUDGET` mode (`0` off, `1` observe, `2` active, `UNREAD_U32` until first query).
static AI_BUDGET_MODE: AtomicU32 = AtomicU32::new(UNREAD_U32);
/// Cached per-tick OOS wake budget count (`DEFAULT_AI_BUDGET` or custom `20..=2000`).
static AI_BUDGET_CAP: AtomicU32 = AtomicU32::new(0);

/// Parse an unsigned decimal ASCII integer from `bytes` (up to `max_digits`), returning `None` on invalid input.
fn parse_ascii_u64(bytes: &[u8], max_digits: usize) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > max_digits {
        return None;
    }
    let mut val = 0u64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + u64::from(b - b'0');
    }
    Some(val)
}

/// Parse `X4MP_SPIKE_LOG` ASCII text (`"1"` -> `25_000 us`, `"5".."10000"` -> `ms * 1000 us`, else `0`).
pub(super) fn parse_spike_threshold_us(bytes: &[u8]) -> u64 {
    let Some(val) = parse_ascii_u64(bytes, 5) else {
        return 0;
    };
    if val == 1 {
        DEFAULT_SPIKE_THRESHOLD_US
    } else if (MIN_SPIKE_MS..=MAX_SPIKE_MS).contains(&val) {
        val * 1_000
    } else {
        0
    }
}

/// Parse `X4MP_AI_BUDGET` ASCII text into `(mode, budget)` (unset/`2`=act 160 on experimental, `0`=off, `1`=obs 160, `20..=2000`=act N).
pub(super) fn parse_ai_budget(bytes: &[u8]) -> (u32, usize) {
    if bytes.is_empty() {
        return (2, DEFAULT_AI_BUDGET);
    }
    let Some(val) = parse_ascii_u64(bytes, 4) else {
        return (0, 0);
    };
    let n = val as usize;
    if n == 1 {
        (1, DEFAULT_AI_BUDGET)
    } else if n == 2 {
        (2, DEFAULT_AI_BUDGET)
    } else if (MIN_AI_BUDGET..=MAX_AI_BUDGET).contains(&n) {
        (2, n)
    } else {
        (0, 0)
    }
}

/// Read and cache `X4MP_SPIKE_LOG` threshold in microseconds (`0` default OFF).
pub(crate) fn spike_threshold_us() -> u64 {
    let cached = SPIKE_THRESHOLD_US.load(Acquire);
    if cached != UNREAD_U64 {
        return cached;
    }
    let mut text = [0u8; 8];
    let len = net::environment_variable(SPIKE_SWITCH_KEY, &mut text) as usize;
    let parsed = if len <= text.len() { parse_spike_threshold_us(&text[..len]) } else { 0 };
    SPIKE_THRESHOLD_US.store(parsed, Release);
    parsed
}

/// Read and cache `X4MP_AI_BUDGET` `(mode, budget)` (`(2, 160)` default ON; `=0` disables).
pub(crate) fn ai_budget_config() -> (u32, usize) {
    let cached = AI_BUDGET_MODE.load(Acquire);
    if cached != UNREAD_U32 {
        return (cached, AI_BUDGET_CAP.load(Acquire) as usize);
    }
    let mut text = [0u8; 8];
    let len = net::environment_variable(AI_BUDGET_SWITCH_KEY, &mut text) as usize;
    let (mode, cap) = if len <= text.len() { parse_ai_budget(&text[..len]) } else { (0, 0) };
    AI_BUDGET_CAP.store(cap as u32, Release);
    AI_BUDGET_MODE.store(mode, Release);
    (mode, cap)
}

/// Return `true` when `X4MP_AI_BUDGET` is active or observing (default ON unless explicitly set to `0`).
pub(crate) fn ai_budget_enabled() -> bool {
    ai_budget_config().0 != 0
}

/// Return the cached spike threshold without probing the environment (`0` when unread).
pub(super) fn spike_threshold_now() -> u64 {
    match SPIKE_THRESHOLD_US.load(Acquire) {
        UNREAD_U64 => 0,
        v => v,
    }
}

/// Return the cached `(mode, budget)` without probing the environment (`(0, 0)` when unread).
pub(super) fn ai_budget_now() -> (u32, usize) {
    match AI_BUDGET_MODE.load(Acquire) {
        UNREAD_U32 => (0, 0),
        mode => (mode, AI_BUDGET_CAP.load(Acquire) as usize),
    }
}

/// Compute the bitmask of hook sites requested by `(oos_mode, spike_threshold_us, ai_budget_mode)`.
pub(super) const fn desired_mask(oos_mode: u32, spike_us: u64, ai_mode: u32) -> u32 {
    (if oos_mode != 0 { OOS_MASK } else { 0 })
        | (if spike_us != 0 { SPIKE_MASK } else { 0 })
        | (if ai_mode != 0 { AI_BUDGET_MASK } else { 0 })
}

/// The sites that decide which sectors and scripts run in a step: the far sectors' pace, the scripts' budget and the
/// sectors that have an owner.
fn pace_mask(ai_mode: u32) -> u32 {
    let owners = if sector_owner::requested() { OOS_MASK | AI_BUDGET_MASK } else { 0 };
    desired_mask(x4::perf_hooks::oos_stride_mode(), 0, ai_mode) | owners
}

/// Return `true` when any of `X4MP_OOS_STRIDE`, `X4MP_OOS_SHARD`, `X4MP_AI_BUDGET`, or `X4MP_SPIKE_LOG` is enabled, or X4's list of
/// octrees is walked under its lock (`given_back`).
pub(crate) fn requested() -> bool {
    x4::perf_hooks::oos_stride_mode() != 0
        || spike_threshold_us() != 0
        || ai_budget_enabled()
        || sector_owner::requested()
        || sector_owner::by_sector::is_on()
        || given_back::is_on()
        || given_back::test_ms() != 0
}

/// Single-branch fast check called on admitted ticks to arm lazily once `boot_phase == 3`.
pub(crate) fn ensure_installed() -> bool {
    let pace = pace_mask(ai_budget_config().0); // reads the owners' switches, the counter's among them
    let counted = if sector_owner::by_sector::is_on() { COUNTED_MASK } else { 0 };
    let walked = if given_back::is_on() || given_back::test_ms() != 0 { GIVEN_BACK_MASK } else { 0 };
    let want = pace | desired_mask(0, spike_threshold_us(), 0) | counted | walked;
    if want == 0 || sites::mask_installed(want) {
        return true;
    }
    if gate::boot_phase() < 3 {
        return false;
    }
    sites::install_mask(want)
}

/// At the session's arm, before the load: the hooks can go in at the first step, or nobody asked for them. A PC where
/// they cannot does not start, as with every other hook of the session, instead of stopping everyone in the game.
pub(crate) fn prepared() -> bool {
    pace_mask(ai_budget_config().0) == 0 || sites::prepared()
}

/// A hook that decides which sectors and scripts run in a step was asked for and refused in this session, even if a
/// later step got it in: the steps between ran in another way than on the other PCs.
pub(crate) fn refused() -> bool {
    pace_mask(ai_budget_now().0) != 0 && sites::refused_count() != 0
}

/// Advance the per-step spike boundary on the frame thread (zero work when `X4MP_SPIKE_LOG` is off).
pub(crate) fn on_step(tick: u64) {
    let threshold_us = spike_threshold_now();
    if threshold_us != 0 {
        dispatch::on_step(tick, threshold_us);
    }
}

/// Restore all installed OOS stride, AI budget, and spike-logger hooks and reset counters at gate stop.
pub(crate) fn restore() -> bool {
    dispatch::reset();
    sites::remove()
}

/// Append compact `oosh_*`, `aib_*`, and `spk_*` telemetry fields to the `BACKGROUND` or `PERF_W2` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mask = sites::installed_mask();
    let refused = sites::refused_count();
    let thr = spike_threshold_now();
    let oos = x4::perf_hooks::oos_stride_mode();
    let (aib_mode, aib_bgt) = ai_budget_now();
    if oos == 0 && thr == 0 && aib_mode == 0 && mask == 0 && refused == 0 {
        return;
    }
    row.u64("oosh_mask", u64::from(mask));
    row.u64("oosh_ref", refused);
    if oos != 0 {
        let (w_stag, s_skip) = dispatch::oos_action_counts();
        row.u64("oosh_w_stag", w_stag);
        row.u64("oosh_s_skip", s_skip);
        row.u64("oosh_oos_c", dispatch::oos_sector_calls());
        row.u64("oosh_oos_us", dispatch::oos_sector_us());
    }
    if aib_mode != 0 {
        let (due, def, peak) = dispatch::ai_budget_counts();
        row.u64("aib_mode", u64::from(aib_mode));
        row.u64("aib_bgt", aib_bgt as u64);
        row.u64("aib_due", due);
        row.u64("aib_def", def);
        row.u64("aib_peak", peak);
    }
    if thr != 0 || dispatch::spike_count() != 0 {
        let (last_tick, last_us) = dispatch::spike_last();
        row.u64("spk_thr", thr);
        row.u64("spk_cnt", dispatch::spike_count());
        row.u64("spk_max", dispatch::spike_max_us());
        row.u64("spk_ltick", last_tick);
        row.u64("spk_lus", last_us);
    }
}
