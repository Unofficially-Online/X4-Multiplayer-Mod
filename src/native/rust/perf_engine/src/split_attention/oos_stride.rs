//! Deterministic OOS Wake-Wheel Staggering & Sector Stride Policy (`X4MP_OOS_STRIDE=0|1|2`, default OFF).
//! Spreads thundering-herd OOS AI timed wakes and off-stride OOS `Sector::Move` ticks deterministically.

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

use super::oos_shard_live::{self, SHARD_MODE_ACTIVE, SHARD_MODE_OFF};
use super::oos_sharding::{
    OosSectorLoad, OosStridePolicy, STRIDE_EMPTY_4X, STRIDE_EVERY_TICK, STRIDE_QUIET_2X,
};

/// Environment switch key (`0` off default, `1` observe, `2` active OOS wake stagger + sector stride).
pub const OOS_STRIDE_SWITCH: &CStr = c"X4MP_OOS_STRIDE";
/// Disabled mode (default when unset or invalid).
pub const OOS_MODE_OFF: u8 = 0;
/// Observe mode: counts how many OOS wakes/sectors would be staggered without mutating X4.
pub const OOS_MODE_OBSERVE: u8 = 1;
/// Active mode: deterministically staggers OOS AI timed wakes and strides OOS `Sector::Move`.
pub const OOS_MODE_ACTIVE: u8 = 2;

/// Minimum X4 component attention level considered High Attention / In-Sector (`U::Sector::Move` threshold `5`).
pub const HIGH_ATTENTION_MIN: i32 = 5;
/// Maximum X4 attention level treated as far/empty OOS (`4x` sector stride, `16`-tick wake spread).
pub const EMPTY_OOS_MAX_ATT: i32 = 2;
/// Quiet/low OOS wake spread window in ticks (`8` ticks = `~133 ms` at 60 Hz).
pub const QUIET_OOS_WAKE_WINDOW: u64 = 8;
/// Far/empty OOS wake spread window in ticks (`16` ticks = `~267 ms` at 60 Hz).
pub const EMPTY_OOS_WAKE_WINDOW: u64 = 16;

/// Sentinel stored before `X4MP_OOS_STRIDE` has been read from the environment.
const UNREAD: u8 = u8::MAX;

/// Static `.bss` runtime telemetry for `X4MP_OOS_STRIDE` (`no_std`, zero heap allocation).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_OOS_STRIDE` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Cumulative OOS AI timed wakes inspected (`oos_w_seen`).
    wakes_seen: AtomicU64,
    /// Cumulative OOS AI timed wakes staggered (or would-stagger in observe mode) (`oos_w_stag`).
    wakes_staggered: AtomicU64,
    /// Cumulative OOS `Sector::Move` calls inspected (`oos_s_seen`).
    sectors_seen: AtomicU64,
    /// Cumulative OOS `Sector::Move` calls skipped (or would-skip in observe mode) (`oos_s_skip`).
    sectors_skipped: AtomicU64,
}

impl State {
    /// Const-initialize zeroed OOS stride state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            wakes_seen: AtomicU64::new(0),
            wakes_staggered: AtomicU64::new(0),
            sectors_seen: AtomicU64::new(0),
            sectors_skipped: AtomicU64::new(0),
        }
    }
}

/// Process-wide static OOS stride runtime state.
static STATE: State = State::new();

/// Parse `X4MP_OOS_STRIDE` from byte length `len` and leading byte `first` (`0..=2`, default `2` active).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    if len == 0 {
        return OOS_MODE_ACTIVE;
    }
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= OOS_MODE_ACTIVE => digit,
        _ => OOS_MODE_OFF,
    }
}

/// Read and cache `X4MP_OOS_STRIDE` only (`0` off default, `1` observe, `2` active).
pub fn stride_mode_only() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = crate::switches::setting(OOS_STRIDE_SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Return effective OOS hook mode (`max(X4MP_OOS_STRIDE, X4MP_OOS_SHARD)`), `0` when both are off.
pub fn mode() -> u8 {
    let s = stride_mode_only();
    let sh = oos_shard_live::mode();
    if sh > s { sh } else { s }
}

/// Override cached `X4MP_OOS_STRIDE` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= OOS_MODE_ACTIVE { value } else { OOS_MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Fold a 64-bit component runtime ID deterministically into a 16-bit phase key.
#[inline]
pub const fn fold_rid_u16(rid: u64) -> u16 {
    let lo = (rid as u32) ^ ((rid >> 32) as u32);
    (lo as u16) ^ ((lo >> 16) as u16)
}

/// Map an X4 attention level to its deterministic OOS sector tick stride (`1`, `2`, or `4`).
#[inline]
pub const fn stride_for_attention(attention: i32) -> u8 {
    if attention >= HIGH_ATTENTION_MIN {
        STRIDE_EVERY_TICK
    } else if attention <= EMPTY_OOS_MAX_ATT {
        STRIDE_EMPTY_4X
    } else {
        STRIDE_QUIET_2X
    }
}

/// Map an X4 attention level to its deterministic OOS AI wake-wheel stagger window (`1`, `8`, or `16` ticks).
#[inline]
pub const fn wake_window_for_attention(attention: i32) -> u64 {
    if attention >= HIGH_ATTENTION_MIN {
        1
    } else if attention <= EMPTY_OOS_MAX_ATT {
        EMPTY_OOS_WAKE_WINDOW
    } else {
        QUIET_OOS_WAKE_WINDOW
    }
}

/// Compute a deterministic staggered OOS wake time (`>= orig_wake_s`) from portable `(sector_key, entity_key)`.
pub fn compute_staggered_wake(
    orig_wake_s: f64,
    step_dt_s: f64,
    sector_key: u64,
    entity_key: u64,
    attention: i32,
) -> f64 {
    let window = wake_window_for_attention(attention);
    if window <= 1
        || sector_key == 0
        || entity_key == 0
        || !orig_wake_s.is_finite()
        || orig_wake_s <= 0.0
        || !step_dt_s.is_finite()
        || step_dt_s <= 0.0
    {
        return orig_wake_s;
    }
    let ratio = orig_wake_s / step_dt_s;
    if !ratio.is_finite() || ratio < 0.0 || ratio > 4_503_599_627_370_496.0 {
        return orig_wake_s;
    }
    let orig_tick = ratio as u64;
    let key = fold_rid_u16(sector_key) ^ fold_rid_u16(entity_key);
    let target_phase = u64::from(key) % window;
    let cur_phase = orig_tick % window;
    let delta_ticks = (target_phase + window - cur_phase) % window;
    if delta_ticks == 0 {
        return orig_wake_s;
    }
    let shifted = orig_wake_s + (delta_ticks as f64) * step_dt_s;
    if shifted.is_finite() && shifted >= orig_wake_s { shifted } else { orig_wake_s }
}

/// Apply `X4MP_OOS_STRIDE` / `X4MP_OOS_SHARD` wake policy; fails closed on unmapped portable key (`0`).
pub fn stagger_wake(
    orig_wake_s: f64,
    step_dt_s: f64,
    sector_key: u64,
    entity_key: u64,
    attention: i32,
) -> f64 {
    let sm = stride_mode_only();
    let shm = oos_shard_live::mode();
    if (sm == OOS_MODE_OFF && shm == SHARD_MODE_OFF)
        || attention >= HIGH_ATTENTION_MIN
        || sector_key == 0
        || entity_key == 0
    {
        return orig_wake_s;
    }
    let player_here = super::is_player_sector(oos_shard_live::fold_sector_id_u32(sector_key));
    if player_here {
        return orig_wake_s;
    }
    if shm != SHARD_MODE_OFF {
        oos_shard_live::observe_wake(sector_key, attention);
    }
    STATE.wakes_seen.fetch_add(1, Relaxed);
    let staggered = compute_staggered_wake(orig_wake_s, step_dt_s, sector_key, entity_key, attention);
    if staggered.to_bits() != orig_wake_s.to_bits() {
        STATE.wakes_staggered.fetch_add(1, Relaxed);
    }
    if sm == OOS_MODE_ACTIVE || shm == SHARD_MODE_ACTIVE { staggered } else { orig_wake_s }
}

/// Evaluate deterministic OOS `Sector::Move` stride and shard policy; fails closed on unmapped key (`0`).
pub fn should_tick_sector(tick: u64, sector_key: u64, attention: i32) -> bool {
    let sm = stride_mode_only();
    let shm = oos_shard_live::mode();
    if (sm == OOS_MODE_OFF && shm == SHARD_MODE_OFF) || sector_key == 0 {
        return true;
    }
    let player_here = super::is_player_sector(oos_shard_live::fold_sector_id_u32(sector_key));
    let shard_due = if shm != SHARD_MODE_OFF {
        oos_shard_live::on_sector_move(tick, sector_key, attention, player_here)
    } else {
        true
    };
    if attention >= HIGH_ATTENTION_MIN || player_here {
        return true;
    }
    let stride_due = if sm != OOS_MODE_OFF {
        STATE.sectors_seen.fetch_add(1, Relaxed);
        let sector_id = fold_rid_u16(sector_key);
        let load = if attention <= EMPTY_OOS_MAX_ATT {
            OosSectorLoad { sector_id, ..OosSectorLoad::EMPTY }
        } else {
            OosSectorLoad { sector_id, ship_count: 3, ..OosSectorLoad::EMPTY }
        };
        let due = OosStridePolicy::DEFAULT.should_tick_oos_sector(tick, sector_id, load, false);
        if !due {
            STATE.sectors_skipped.fetch_add(1, Relaxed);
        }
        if sm == OOS_MODE_ACTIVE { due } else { true }
    } else {
        true
    };
    shard_due && stride_due
}

/// Return cumulative `(wakes_seen, wakes_staggered, sectors_seen, sectors_skipped)` counters.
pub fn counters() -> (u64, u64, u64, u64) {
    (
        STATE.wakes_seen.load(Relaxed),
        STATE.wakes_staggered.load(Relaxed),
        STATE.sectors_seen.load(Relaxed),
        STATE.sectors_skipped.load(Relaxed),
    )
}

/// Reset OOS stride and live shard counters at gate shutdown; always returns `true`.
pub fn restore() -> bool {
    STATE.wakes_seen.store(0, Relaxed);
    STATE.wakes_staggered.store(0, Relaxed);
    STATE.sectors_seen.store(0, Relaxed);
    STATE.sectors_skipped.store(0, Relaxed);
    oos_shard_live::restore()
}

/// Append `oos_*` and `oos_sh_*` telemetry fields when either switch is enabled.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m != UNREAD && m != OOS_MODE_OFF {
        row.uint("oos_mode", u32::from(m));
        row.u64("oos_w_seen", STATE.wakes_seen.load(Relaxed));
        row.u64("oos_w_stag", STATE.wakes_staggered.load(Relaxed));
        row.u64("oos_s_seen", STATE.sectors_seen.load(Relaxed));
        row.u64("oos_s_skip", STATE.sectors_skipped.load(Relaxed));
    }
    oos_shard_live::fields(row);
}
