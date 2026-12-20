//! Phase 6c: Zero-Pause Async Sector Merkle Resync Engine (`X4MP_MERKLE_RESYNC`).
//! Switch: 0 off (default), 1 observe/hash-only, 2 active async repair with future-tick atomic apply.

pub mod patch;
pub mod protocol;
pub mod tree;
pub mod wire;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

pub use patch::{ApplyReport, DEFAULT_BATCH_CAP, DiffBatch, DiffKind, EntityPatch, WakePatch};
pub use protocol::{
    ApplyAction, MAX_ROUNDS, REASON_INVALID_ARGS, REASON_MAX_ROUNDS, REASON_MISSED_APPLY_TICK,
    REASON_UNREPAIRABLE, ResyncSession, SessionState,
};
pub use tree::{MAX_SECTORS, SectorMerkle, hash_root_slice, hash_sector_slice};
pub use wire::{
    ApplyBarrierAck, AsyncPhase, AsyncResyncSession, AsyncTickAction, BARRIER_STAGE_APPLIED_OK,
    BARRIER_STAGE_ESCALATE, BARRIER_STAGE_READY, CHUNK_FLAG_COMPRESSED, CHUNK_FLAG_DELTA, CanonicalPatch,
    DEFAULT_APPLY_LEAD_K, DEFAULT_STAGED_CAP, EscalationReason, MAX_CHUNK_ENTITIES,
    MAX_DIVERGED_SECTORS_BUDGET, MAX_WAKE_BATCH, RootAnnounce, SUBTREE_EXCHANGE_TICKS,
    SUBTREE_PHASE_CONFIRMED, SUBTREE_PHASE_REQUEST, SUBTREE_PHASE_RESPONSE, SectorPatchChunk, SubtreeRequest,
    WIRE_HEADER_LEN, WIRE_MAGIC, WIRE_MAX_PAYLOAD, WIRE_OVERHEAD, WIRE_TRAILER_LEN, WIRE_VERSION,
    WakePatchBatch, WireError, WireMessage, WireTag, compute_sector_diff_mask, count_mask_sectors,
    crc32_ieee, decode_msg, encode_msg, mask_has_sector,
};

/// Environment variable name controlling the sector Merkle resync engine.
pub const SWITCH_NAME: &CStr = c"X4MP_MERKLE_RESYNC";
/// Disabled mode (default when `X4MP_MERKLE_RESYNC` is unset or `0`).
pub const MODE_OFF: u32 = 0;
/// Observe-only mode: compute sector Merkle trees and count mismatches without patching.
pub const MODE_OBSERVE: u32 = 1;
/// Active async repair mode: stream sector diffs without pausing and apply at `apply_tick`.
pub const MODE_ACTIVE: u32 = 2;

/// Sentinel value indicating `MODE` has not yet been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_MERKLE_RESYNC` mode (`UNREAD` until first query).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Total Merkle root comparison checks performed (`mrk_checks`).
static CHECKS: AtomicU64 = AtomicU64::new(0);
/// Total checks where a client root differed from the host root (`mrk_mismatches`).
static MISMATCHES: AtomicU64 = AtomicU64::new(0);
/// Cumulative count of diverging sectors pinpointed across mismatches (`mrk_sectors_diff`).
static SECTORS_DIFF: AtomicU64 = AtomicU64::new(0);
/// Cumulative count of diff patch records applied in place (`mrk_patches_applied`).
static PATCHES_APPLIED: AtomicU64 = AtomicU64::new(0);
/// Cumulative count of AI script `WakePatch` records applied in place (`mrk_wakes_applied`).
static WAKES_APPLIED: AtomicU64 = AtomicU64::new(0);
/// Cumulative count of resync sessions that reached bit-exact `Converged` (`mrk_converged`).
static CONVERGED: AtomicU64 = AtomicU64::new(0);
/// Cumulative count of fail-closed fallbacks to full resync (`mrk_fallbacks`).
static FALLBACKS: AtomicU64 = AtomicU64::new(0);

/// Parse raw environment text (`len` bytes, leading byte `first`) into `0..=2` (default 0 off).
fn parse_mode(len: u32, first: u8) -> u32 {
    match (len, first) {
        (1, b'1') => MODE_OBSERVE,
        (1, b'2') => MODE_ACTIVE,
        _ => MODE_OFF,
    }
}

/// Read and cache `X4MP_MERKLE_RESYNC` on first use (0 off default, 1 observe, 2 active).
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = crate::switches::setting(SWITCH_NAME, &mut text);
            let parsed = parse_mode(len, text[0]);
            MODE.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Return the cached mode without reading the environment (0 if not yet read).
pub fn mode_cached() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => MODE_OFF,
        cached => cached,
    }
}

/// Override the cached mode (`0..=2`; out-of-range values fail closed to `MODE_OFF`).
pub fn set_mode(value: u32) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    MODE.store(clamped, Release);
}

/// Record one Merkle root check and the number of diverging sectors pinpointed (0 when equal).
pub fn record_check(diverging_sectors: usize) {
    CHECKS.fetch_add(1, Relaxed);
    if diverging_sectors > 0 {
        MISMATCHES.fetch_add(1, Relaxed);
        SECTORS_DIFF.fetch_add(diverging_sectors as u64, Relaxed);
    }
}

/// Record telemetry from an in-place `DiffBatch::apply_in_place` pass.
pub fn record_apply(report: ApplyReport) {
    if report.aborted_unrepairable {
        FALLBACKS.fetch_add(1, Relaxed);
        return;
    }
    let total = u64::from(report.entities_applied)
        + u64::from(report.wakes_applied)
        + u64::from(report.removals_applied);
    if total != 0 {
        PATCHES_APPLIED.fetch_add(total, Relaxed);
    }
    if report.wakes_applied != 0 {
        WAKES_APPLIED.fetch_add(u64::from(report.wakes_applied), Relaxed);
    }
}

/// Record terminal protocol state transitions (`Converged` or fail-closed `NeedsFullResync`).
pub fn record_outcome(state: SessionState) {
    match state {
        SessionState::Converged { .. } => {
            CONVERGED.fetch_add(1, Relaxed);
        }
        SessionState::NeedsFullResync { .. } => {
            FALLBACKS.fetch_add(1, Relaxed);
        }
        SessionState::Idle | SessionState::Streaming { .. } | SessionState::Scheduled { .. } => {}
    }
}

/// Reset all telemetry counters to zero (does not alter `MODE`).
pub fn reset_stats() {
    CHECKS.store(0, Relaxed);
    MISMATCHES.store(0, Relaxed);
    SECTORS_DIFF.store(0, Relaxed);
    PATCHES_APPLIED.store(0, Relaxed);
    WAKES_APPLIED.store(0, Relaxed);
    CONVERGED.store(0, Relaxed);
    FALLBACKS.store(0, Relaxed);
}

/// Restore any sites owned by `merkle_resync` at gate stop (pure Rust state: always succeeds).
pub fn restore() -> bool {
    MODE.store(MODE_OFF, Release);
    true
}

/// Append `mrk_*` telemetry fields to a status row once the switch was read or any check ran.
pub fn fields(row: &mut Row<'_>) {
    if MODE.load(Relaxed) == UNREAD && CHECKS.load(Relaxed) == 0 {
        return;
    }
    row.u64("mrk_mode", u64::from(mode_cached()));
    row.u64("mrk_checks", CHECKS.load(Relaxed));
    row.u64("mrk_mismatches", MISMATCHES.load(Relaxed));
    row.u64("mrk_sectors_diff", SECTORS_DIFF.load(Relaxed));
    row.u64("mrk_patches_applied", PATCHES_APPLIED.load(Relaxed));
    row.u64("mrk_wakes_applied", WAKES_APPLIED.load(Relaxed));
    row.u64("mrk_converged", CONVERGED.load(Relaxed));
    row.u64("mrk_fallbacks", FALLBACKS.load(Relaxed));
}
