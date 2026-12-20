//! GGPO-style speculative execution and O(1) rollback ring over `SimStore[2]` (Section 6 #6).
//! Switch `X4MP_SPECULATE`: 0 = off (default), 1 = shadow/measure mispredict rate, 2 = active speculation.

pub(crate) mod predictor;
pub(crate) mod ring;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

use predictor::{InputFrame, InputPredictor};
use ring::{MAX_DEPTH, RollbackAction, SpecRing};

/// Environment variable selecting the speculative execution mode (0 off, 1 shadow, 2 active).
pub(crate) const SWITCH: &CStr = c"X4MP_SPECULATE";
/// Maximum remote player slots tracked by the runtime input predictor (matches `u16` mask).
pub(crate) const MAX_SLOTS: usize = 16;

/// Mode value: speculative execution disabled (default).
pub(crate) const MODE_OFF: u32 = 0;
/// Mode value: shadow prediction measuring hit/mispredict rate without rolling back live state.
pub(crate) const MODE_SHADOW: u32 = 1;
/// Mode value: active speculative stepping with O(1) bank-index rollback on mispredict.
pub(crate) const MODE_ACTIVE: u32 = 2;

/// Unread sentinel for `MODE`.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_SPECULATE` mode (`UNREAD` until first query).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Frame-thread runtime speculative rollback ring.
static RUNTIME_RING: Cell<[SpecRing<MAX_DEPTH>; 1]> = Cell::new([SpecRing::new()]);
/// Frame-thread runtime remote-player input predictor.
static RUNTIME_PREDICTOR: Cell<[InputPredictor<MAX_SLOTS>; 1]> = Cell::new([InputPredictor::new()]);

/// Cumulative speculative steps accepted by the runtime ring.
static STAT_STEPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative speculative steps confirmed with zero rollback.
static STAT_HITS: AtomicU64 = AtomicU64::new(0);
/// Cumulative mispredictions triggering rollback.
static STAT_ROLLBACKS: AtomicU64 = AtomicU64::new(0);
/// Cumulative out-of-window confirmations ignored.
static STAT_OUT_OF_WINDOW: AtomicU64 = AtomicU64::new(0);
/// Cumulative speculative step attempts rejected by the depth cap.
static STAT_DEPTH_CAPS: AtomicU64 = AtomicU64::new(0);
/// High-water mark of in-flight speculative depth.
static STAT_MAX_DEPTH: AtomicU64 = AtomicU64::new(0);
/// Current number of unconfirmed speculative ticks in flight.
static STAT_DEPTH: AtomicU64 = AtomicU64::new(0);

/// Parse `X4MP_SPECULATE` from length `k` and first byte `first` (`0..=2`, default `0`).
pub(crate) const fn mode_of(k: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        1 if digit <= MODE_ACTIVE as u8 => digit as u32,
        _ => MODE_OFF,
    }
}

/// Return the cached `X4MP_SPECULATE` mode, reading the environment variable on first call.
pub(crate) fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = super::switches::setting(SWITCH, &mut text);
            let parsed = mode_of(k, text[0]);
            MODE.store(parsed, Release);
            parsed
        }
        m => m,
    }
}

/// Return `true` when `X4MP_SPECULATE` is enabled in shadow (1) or active (2) mode.
pub(crate) fn active() -> bool {
    mode() != MODE_OFF
}

/// Override the cached speculative execution mode between steps (clamped to `0..=2`).
pub(crate) fn set_mode(value: u32) {
    MODE.store(value.min(MODE_ACTIVE), Release);
}

/// Reset the runtime ring and predictor to anchor at `confirmed_tick` on the frame thread.
pub(crate) fn reset_at(confirmed_tick: u64) {
    RUNTIME_RING.with_mut(|r| r[0].reset(confirmed_tick));
    RUNTIME_PREDICTOR.with_mut(|p| p[0].reset());
    STAT_DEPTH.store(0, Relaxed);
}

/// Predict remote `slot`'s input frame for `tick` on the frame thread.
pub(crate) fn predict_slot(slot: usize, tick: u64) -> InputFrame {
    RUNTIME_PREDICTOR.with_mut(|p| p[0].predict(slot, tick))
}

/// Begin one speculative step in the runtime ring on the frame thread; returns `false` if capped or off.
pub(crate) fn begin_step(bank_idx: usize, predicted_input: InputFrame) -> bool {
    if !active() {
        return false;
    }
    let (ok, depth, max_depth) = RUNTIME_RING.with_mut(|r| {
        let accepted = r[0].begin_speculative_step(bank_idx, predicted_input);
        (accepted, r[0].depth() as u64, r[0].spec_max_depth() as u64)
    });
    if ok {
        STAT_STEPS.fetch_add(1, Relaxed);
        STAT_DEPTH.store(depth, Relaxed);
        STAT_MAX_DEPTH.fetch_max(max_depth, Relaxed);
    } else {
        STAT_DEPTH_CAPS.fetch_add(1, Relaxed);
    }
    ok
}

/// Reconcile a confirmed remote input frame against the runtime predictor and ring on the frame thread.
pub(crate) fn confirm(confirmed_input: InputFrame) -> RollbackAction {
    if !active() {
        return RollbackAction::OutOfWindow;
    }
    RUNTIME_PREDICTOR.with_mut(|p| {
        let _ = p[0].reconcile(confirmed_input);
    });
    let (action, depth) = RUNTIME_RING.with_mut(|r| {
        let act = r[0].confirm_or_rollback(confirmed_input);
        (act, r[0].depth() as u64)
    });
    STAT_DEPTH.store(depth, Relaxed);
    match action {
        RollbackAction::ConfirmedNoop => {
            STAT_HITS.fetch_add(1, Relaxed);
        }
        RollbackAction::RollbackTo { .. } => {
            STAT_ROLLBACKS.fetch_add(1, Relaxed);
        }
        RollbackAction::OutOfWindow => {
            STAT_OUT_OF_WINDOW.fetch_add(1, Relaxed);
        }
    }
    action
}

/// Reset runtime speculative state on session teardown; always returns `true`.
pub(crate) fn restore() -> bool {
    RUNTIME_RING.with_mut(|r| r[0] = SpecRing::new());
    RUNTIME_PREDICTOR.with_mut(|p| p[0].reset());
    STAT_DEPTH.store(0, Relaxed);
    true
}

/// Write `spec_*` status counters into `row` once `X4MP_SPECULATE` has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = MODE.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("spec_mode", m);
    row.u64("spec_steps", STAT_STEPS.load(Relaxed));
    row.u64("spec_hits", STAT_HITS.load(Relaxed));
    row.u64("spec_rollbacks", STAT_ROLLBACKS.load(Relaxed));
    row.u64("spec_max_depth", STAT_MAX_DEPTH.load(Relaxed));
    row.u64("spec_depth", STAT_DEPTH.load(Relaxed));
    row.u64("spec_out_of_window", STAT_OUT_OF_WINDOW.load(Relaxed));
    row.u64("spec_depth_caps", STAT_DEPTH_CAPS.load(Relaxed));
}
