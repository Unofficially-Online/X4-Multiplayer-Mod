//! Phase 4b (`perf/script_vm`): deterministic Rust AI/MD register bytecode VM with copy-on-write values,
//! fixed-shard parallel execution, ordered barrier commit, and native fallback hand-back.
//! Switch `X4MP_SCRIPT_VM`: 0 off (default) | 1 verify | 2 parallel replace. Fields `svm_*` in the status row.
pub mod aot_hot;
pub mod bytecode;
pub mod commit;
pub mod live_bridge;
pub mod value;
pub mod vm;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

/// Environment switch key (`0` off default, `1` verify, `2` parallel replace).
const SWITCH: &CStr = c"X4MP_SCRIPT_VM";
/// Sentinel indicating `MODE` has not yet been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_SCRIPT_VM` mode.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Number of VM shard/pass runs completed.
static RUNS: AtomicU64 = AtomicU64::new(0);
/// Cumulative bytecode instructions executed.
static INSTRUCTIONS: AtomicU64 = AtomicU64::new(0);
/// Cumulative side effects emitted.
static EFFECTS: AtomicU64 = AtomicU64::new(0);
/// Cumulative entities handed back to X4's native VM.
static FALLBACKS: AtomicU64 = AtomicU64::new(0);
/// Cumulative verify-mode digest mismatches.
static MISMATCHES: AtomicU64 = AtomicU64::new(0);

/// Decode a switch setting of length `k` and first byte `first` (`unset` when `k == 0`).
pub(crate) fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// Active `X4MP_SCRIPT_VM` mode: 0 off (default), 1 verify, 2 parallel replace.
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::switches::setting(SWITCH, &mut text);
            let m = mode_of(k, text[0], 2, 0);
            MODE.store(m, Release);
            m
        }
        m => m,
    }
}

/// Record telemetry from a completed shard or pass execution.
pub fn record_run(stats: &vm::ShardStats) {
    RUNS.fetch_add(1, Relaxed);
    INSTRUCTIONS.fetch_add(stats.instructions, Relaxed);
    EFFECTS.fetch_add(stats.effects, Relaxed);
    FALLBACKS.fetch_add(stats.fallbacks, Relaxed);
}

/// Record a verify-mode mismatch against native execution.
pub fn record_mismatch() {
    MISMATCHES.fetch_add(1, Relaxed);
}

/// Override cached `X4MP_SCRIPT_VM` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u32) {
    MODE.store(if value <= 2 { value } else { 0 }, Release);
}

/// Step live `ScriptVM` AOT hot kernels at a game step boundary (`0` when off/skipped).
pub fn on_step(tick: u64, dt_us: u32) -> u32 {
    let m = mode();
    if m == 0 {
        return 0;
    }
    live_bridge::on_step(tick, dt_us, m)
}

/// Restore any runtime hook state at gate shutdown (resets live step state; always returns `true`).
pub fn restore() -> bool {
    live_bridge::reset_step_state();
    true
}

/// Emit `svm_*` telemetry fields into the perf status row once the switch has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = MODE.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("svm_mode", u64::from(m));
    row.u64("svm_runs", RUNS.load(Relaxed));
    row.u64("svm_instructions", INSTRUCTIONS.load(Relaxed));
    row.u64("svm_effects", EFFECTS.load(Relaxed));
    row.u64("svm_fallbacks", FALLBACKS.load(Relaxed));
    let mismatches = MISMATCHES.load(Relaxed);
    if mismatches != 0 {
        row.u64("svm_mismatches", mismatches);
    }
    live_bridge::fields(row);
}
