//! Live dual-pinned wiring for `X4MP_OOS_STRIDE=0|1|2` and `X4MP_SPIKE_LOG=0|1|<ms>` (both default OFF).
//! Installs lazily at `boot_phase == 3` with zero pin conflicts and zero overhead on normal ticks.
pub(crate) mod dispatch;
pub(crate) mod sites;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Release},
};

use x4::{Row, gate, net};

use sites::{OOS_MASK, SPIKE_MASK};

/// Environment switch for the 9-slot spike logger (`0` off default, `1` = 25 ms, `5..=10000` = custom ms).
const SPIKE_SWITCH_KEY: &CStr = c"X4MP_SPIKE_LOG";
/// Default spike threshold in microseconds when `X4MP_SPIKE_LOG=1` (`25 ms`).
pub(super) const DEFAULT_SPIKE_THRESHOLD_US: u64 = 25_000;
/// Minimum custom millisecond threshold accepted by `X4MP_SPIKE_LOG`.
const MIN_SPIKE_MS: u64 = 5;
/// Maximum custom millisecond threshold accepted by `X4MP_SPIKE_LOG`.
const MAX_SPIKE_MS: u64 = 10_000;
/// Sentinel stored before `X4MP_SPIKE_LOG` has been read from the environment.
const UNREAD: u64 = u64::MAX;

/// Cached spike-log threshold in microseconds (`0` off default, `UNREAD` until first query).
static SPIKE_THRESHOLD_US: AtomicU64 = AtomicU64::new(UNREAD);

/// Parse `X4MP_SPIKE_LOG` ASCII text (`"1"` -> `25_000 us`, `"5".."10000"` -> `ms * 1000 us`, else `0`).
pub(super) fn parse_spike_threshold_us(bytes: &[u8]) -> u64 {
    if bytes.is_empty() || bytes.len() > 5 {
        return 0;
    }
    let mut val = 0u64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return 0;
        }
        val = val * 10 + u64::from(b - b'0');
    }
    if val == 0 {
        0
    } else if val == 1 {
        DEFAULT_SPIKE_THRESHOLD_US
    } else if (MIN_SPIKE_MS..=MAX_SPIKE_MS).contains(&val) {
        val * 1_000
    } else {
        0
    }
}

/// Read and cache `X4MP_SPIKE_LOG` threshold in microseconds (`0` default OFF).
pub(crate) fn spike_threshold_us() -> u64 {
    let cached = SPIKE_THRESHOLD_US.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 8];
    let len = net::environment_variable(SPIKE_SWITCH_KEY, &mut text) as usize;
    let parsed = if len <= text.len() { parse_spike_threshold_us(&text[..len]) } else { 0 };
    SPIKE_THRESHOLD_US.store(parsed, Release);
    parsed
}

/// Return the cached spike threshold without probing the environment (`0` when unread).
pub(super) fn spike_threshold_now() -> u64 {
    match SPIKE_THRESHOLD_US.load(Acquire) {
        UNREAD => 0,
        v => v,
    }
}

/// Compute the bitmask of hook sites requested by `(oos_mode, spike_threshold_us)`.
pub(super) const fn desired_mask(oos_mode: u32, spike_us: u64) -> u32 {
    (if oos_mode != 0 { OOS_MASK } else { 0 }) | (if spike_us != 0 { SPIKE_MASK } else { 0 })
}

/// Return `true` when either `X4MP_OOS_STRIDE` or `X4MP_SPIKE_LOG` was explicitly enabled.
pub(crate) fn requested() -> bool {
    x4::perf_hooks::oos_stride_mode() != 0 || spike_threshold_us() != 0
}

/// Single-branch fast check called on admitted ticks to arm lazily once `boot_phase == 3`.
pub(crate) fn ensure_installed() -> bool {
    let want = desired_mask(x4::perf_hooks::oos_stride_mode(), spike_threshold_us());
    if want == 0 || sites::mask_installed(want) {
        return true;
    }
    if gate::boot_phase() < 3 {
        return false;
    }
    sites::install_mask(want)
}

/// Advance the per-step spike boundary on the frame thread (zero work when `X4MP_SPIKE_LOG` is off).
pub(crate) fn on_step(tick: u64) {
    let threshold_us = spike_threshold_now();
    if threshold_us != 0 {
        dispatch::on_step(tick, threshold_us);
    }
}

/// Restore all installed OOS stride and spike-logger hooks and reset counters cleanly at gate stop.
pub(crate) fn restore() -> bool {
    dispatch::reset();
    sites::remove()
}

/// Append compact `oosh_*` and `spk_*` telemetry fields to the `BACKGROUND` or `PERF_W2` row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mask = sites::installed_mask();
    let refused = sites::refused_count();
    let thr = spike_threshold_now();
    let oos = x4::perf_hooks::oos_stride_mode();
    if oos == 0 && thr == 0 && mask == 0 && refused == 0 {
        return;
    }
    row.u64("oosh_mask", u64::from(mask));
    row.u64("oosh_ref", refused);
    if oos != 0 {
        row.u64("oosh_oos_c", dispatch::oos_sector_calls());
        row.u64("oosh_oos_us", dispatch::oos_sector_us());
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
