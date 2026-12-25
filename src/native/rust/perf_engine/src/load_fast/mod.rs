//! Fast Game-Load & Resync Pipeline (`X4MP_LOAD_FAST`).
//! Switch: 0 off (default), 1 verify (shadow parity checks), 2 active (patch index, template cache, tail parse, octree par).

pub mod nav_octree_par;
pub mod patch_hook;
pub mod patch_index;
pub mod tail_parse;
pub mod template_cache;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

pub use nav_octree_par::{
    DEFAULT_OCTREE_JOBS, MAX_OCTREE_WORKERS, OctreeBuildJob, OctreeBuildResult, OctreeJobKind,
    OctreeLoadPlan, OctreePublishError, PlanSummary, publish_canonical,
};
pub use patch_hook::{
    ERROR_FILE_NOT_FOUND, FILE_ATTRIBUTE_DIRECTORY, GET_FILE_EX_INFO_STANDARD, HOOK_BIT_ATTR_EX_W,
    HOOK_BIT_ATTR_W, HOOK_BIT_CREATE_W, INVALID_FILE_ATTRIBUTES, INVALID_HANDLE_VALUE, LIVE_PATCH_SLOTS,
    LivePatchStatus, MAX_WALK_DIRS, OPEN_EXISTING, Win32FileAttrData, arm_patch_hook, clear_live_catalog,
    dispatch_create_file_read, dispatch_file_attributes, dispatch_file_attributes_ex, extract_ext_rel_path,
    find_iat_slot, find_iat_slot_in_slice, is_dynamic_ext_path, live_authoritative,
    populate_from_extensions_dir, populate_live_catalog, populate_live_catalog_meta, restore_patch_hook,
};
pub use patch_index::{DEFAULT_PATCH_SLOTS, PatchIndex, PatchStats, hash_norm_path, hash_norm_path_pair};
pub use tail_parse::{
    BoundedRing, MAX_TAIL_CHUNKS, MAX_TAIL_WORKERS, MergedTailSummary, ParsedChunkResult, READER_QUEUE_CAP,
    TailChunk, TailPlan, TailSection, X4_LEGACY_QUEUE_CAP, merge_canonical, parse_chunk, plan_tail_split,
};
pub use template_cache::{
    DEFAULT_TEMPLATE_SLOTS, TemplateCache, TemplateCacheStats, TemplateEntry, TemplateKey, TemplateKind,
    manifest_digest_from_mods,
};

/// Environment variable name controlling the fast game-load pipeline.
pub const SWITCH_NAME: &CStr = c"X4MP_LOAD_FAST";
/// Disabled mode (default when `X4MP_LOAD_FAST` is unset or `0`).
pub const MODE_OFF: u32 = 0;
/// Verify mode: execute fast-load data structures beside X4's original paths and verify zero mismatches.
pub const MODE_VERIFY: u32 = 1;
/// Active mode: serve patch-exists lookups, warm template reuse, parallel tail parse, and parallel octree builds.
pub const MODE_ACTIVE: u32 = 2;

/// Sentinel indicating `MODE` has not yet been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_LOAD_FAST` mode (`UNREAD` until first query).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Cumulative `PatchIndex` hits (`lf_patch_hits`).
static PATCH_HITS: AtomicU64 = AtomicU64::new(0);
/// Cumulative `PatchIndex` misses (`lf_patch_misses`).
static PATCH_MISSES: AtomicU64 = AtomicU64::new(0);
/// Cumulative OS `stat()` calls eliminated by `PatchIndex` (`lf_patch_saved_stats`).
static PATCH_SAVED_STATS: AtomicU64 = AtomicU64::new(0);
/// Cumulative `PatchIndex` verify mismatches against OS `stat()` (`lf_patch_mismatches`).
static PATCH_MISMATCHES: AtomicU64 = AtomicU64::new(0);
/// Live cached component templates reported on last sync (`lf_tpl_cached_templates`).
static TPL_CACHED_TEMPLATES: AtomicU64 = AtomicU64::new(0);
/// Live cached macros reported on last sync (`lf_tpl_cached_macros`).
static TPL_CACHED_MACROS: AtomicU64 = AtomicU64::new(0);
/// Cumulative warm template/macro reuse hits (`lf_tpl_warm_hits`).
static TPL_WARM_HITS: AtomicU64 = AtomicU64::new(0);
/// Cumulative cold template/macro insertions (`lf_tpl_cold_inserts`).
static TPL_COLD_INSERTS: AtomicU64 = AtomicU64::new(0);
/// Cumulative manifest-driven cache invalidations (`lf_tpl_invalidations`).
static TPL_INVALIDATIONS: AtomicU64 = AtomicU64::new(0);
/// Cumulative verify-mode template digest mismatches (`lf_tpl_mismatches`).
static TPL_MISMATCHES: AtomicU64 = AtomicU64::new(0);
/// Cumulative tail XML chunks parsed across parallel workers (`lf_tail_chunks`).
static TAIL_CHUNKS: AtomicU64 = AtomicU64::new(0);
/// Cumulative tail XML bytes parsed (`lf_tail_bytes`).
static TAIL_BYTES: AtomicU64 = AtomicU64::new(0);
/// Peak observed depth of the deep bounded reader queue (`lf_tail_q_hwm`).
static TAIL_Q_HWM: AtomicU64 = AtomicU64::new(0);
/// Cumulative full-queue backpressure stalls (`lf_tail_stalls`).
static TAIL_STALLS: AtomicU64 = AtomicU64::new(0);
/// Cumulative load-time Nav-Octree jobs coordinated (`lf_octree_jobs`).
static OCTREE_JOBS: AtomicU64 = AtomicU64::new(0);
/// Last active worker shard count for Nav-Octree builds (`lf_octree_workers`).
static OCTREE_WORKERS: AtomicU64 = AtomicU64::new(0);
/// Cumulative Nav-Octree canonical order or receipt mismatches (`lf_octree_mismatches`).
static OCTREE_MISMATCHES: AtomicU64 = AtomicU64::new(0);

/// Parse raw environment text (`len` bytes, leading byte `first`) into `0..=2` (defaults to `2` active).
pub(crate) fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 0 {
        return MODE_ACTIVE;
    }
    match (len, first) {
        (1, b'1') => MODE_VERIFY,
        (1, b'2') => MODE_ACTIVE,
        _ => MODE_OFF,
    }
}

/// Read and cache `X4MP_LOAD_FAST` on first use (`0` off, `1` verify, `2` active default).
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

/// Record one live `GetFileAttributesW` probe outcome atomically from any X4 loader thread.
pub(crate) fn record_live_patch_probe(hit: bool, saved_stat: bool, mismatch: bool) {
    if hit {
        PATCH_HITS.fetch_add(1, Relaxed);
    } else {
        PATCH_MISSES.fetch_add(1, Relaxed);
    }
    if saved_stat {
        PATCH_SAVED_STATS.fetch_add(1, Relaxed);
    }
    if mismatch {
        PATCH_MISMATCHES.fetch_add(1, Relaxed);
    }
}

/// Return cumulative `PatchIndex` verify mismatches observed so far.
pub fn patch_mismatches() -> u64 {
    PATCH_MISMATCHES.load(Relaxed)
}

/// Return cumulative OS `stat()`/`GetFileAttributesW` calls saved by `PatchIndex`.
pub fn patch_saved_stats() -> u64 {
    PATCH_SAVED_STATS.load(Relaxed)
}

/// Arm live `load_fast` hooks (`X4MP_LOAD_FAST=1` verify or `=2` active); no-op when off.
pub fn arm() -> bool {
    patch_hook::arm_patch_hook()
}

/// Publish a `PatchStats` snapshot into the global `lf_patch_*` counters.
pub fn record_patch_stats(stats: PatchStats) {
    PATCH_HITS.store(stats.hits, Relaxed);
    PATCH_MISSES.store(stats.misses, Relaxed);
    PATCH_SAVED_STATS.store(stats.saved_stats, Relaxed);
    PATCH_MISMATCHES.store(stats.v_mismatches, Relaxed);
}

/// Publish a `TemplateCacheStats` snapshot into the global `lf_tpl_*` counters.
pub fn record_template_stats(stats: TemplateCacheStats) {
    TPL_CACHED_TEMPLATES.store(stats.cached_templates, Relaxed);
    TPL_CACHED_MACROS.store(stats.cached_macros, Relaxed);
    TPL_WARM_HITS.store(stats.warm_hits, Relaxed);
    TPL_COLD_INSERTS.store(stats.cold_inserts, Relaxed);
    TPL_INVALIDATIONS.store(stats.invalidations, Relaxed);
    TPL_MISMATCHES.store(stats.v_mismatches, Relaxed);
}

/// Accumulate parallel XML tail-parse work and bounded reader queue watermarks.
pub fn record_tail_stats(summary: MergedTailSummary, queue_high_water: usize, stalls: u64) {
    TAIL_CHUNKS.fetch_add(u64::from(summary.chunk_count), Relaxed);
    TAIL_BYTES.fetch_add(summary.total_bytes as u64, Relaxed);
    let _ = TAIL_Q_HWM.fetch_max(queue_high_water as u64, Relaxed);
    TAIL_STALLS.fetch_add(stalls, Relaxed);
}

/// Accumulate parallel load-time Nav-Octree plan counters and any verify mismatches.
pub fn record_octree_stats(summary: PlanSummary, mismatches: u64) {
    OCTREE_JOBS.fetch_add(u64::from(summary.job_count), Relaxed);
    OCTREE_WORKERS.store(u64::from(summary.worker_count), Relaxed);
    if mismatches != 0 {
        OCTREE_MISMATCHES.fetch_add(mismatches, Relaxed);
    }
}

/// Reset all `lf_*` telemetry counters to zero without altering `MODE`.
pub fn reset_stats() {
    PATCH_HITS.store(0, Relaxed);
    PATCH_MISSES.store(0, Relaxed);
    PATCH_SAVED_STATS.store(0, Relaxed);
    PATCH_MISMATCHES.store(0, Relaxed);
    TPL_CACHED_TEMPLATES.store(0, Relaxed);
    TPL_CACHED_MACROS.store(0, Relaxed);
    TPL_WARM_HITS.store(0, Relaxed);
    TPL_COLD_INSERTS.store(0, Relaxed);
    TPL_INVALIDATIONS.store(0, Relaxed);
    TPL_MISMATCHES.store(0, Relaxed);
    TAIL_CHUNKS.store(0, Relaxed);
    TAIL_BYTES.store(0, Relaxed);
    TAIL_Q_HWM.store(0, Relaxed);
    TAIL_STALLS.store(0, Relaxed);
    OCTREE_JOBS.store(0, Relaxed);
    OCTREE_WORKERS.store(0, Relaxed);
    OCTREE_MISMATCHES.store(0, Relaxed);
}

/// Restore all live hooks and state owned by `load_fast` at gate stop.
pub fn restore() -> bool {
    let ok = patch_hook::restore_patch_hook();
    MODE.store(MODE_OFF, Release);
    ok
}

/// Append `lf_*` telemetry fields to a status row once the switch was read or any counter is non-zero.
pub fn fields(row: &mut Row<'_>) {
    let hook_status = patch_hook::status();
    let any_activity = hook_status.armed
        || PATCH_HITS.load(Relaxed) != 0
        || PATCH_MISSES.load(Relaxed) != 0
        || PATCH_SAVED_STATS.load(Relaxed) != 0
        || TPL_COLD_INSERTS.load(Relaxed) != 0
        || TAIL_CHUNKS.load(Relaxed) != 0
        || OCTREE_JOBS.load(Relaxed) != 0;
    if MODE.load(Relaxed) == UNREAD && !any_activity {
        return;
    }
    row.u64("lf_mode", u64::from(mode_cached()));
    row.u64("lf_patch_armed", u64::from(hook_status.armed));
    row.u64("lf_patch_auth", u64::from(hook_status.authoritative));
    row.u64("lf_patch_hooks", u64::from(hook_status.hooks_mask));
    row.u64("lf_patch_entries", u64::from(hook_status.entries));
    row.u64("lf_patch_hits", PATCH_HITS.load(Relaxed));
    row.u64("lf_patch_misses", PATCH_MISSES.load(Relaxed));
    row.u64("lf_patch_saved_stats", PATCH_SAVED_STATS.load(Relaxed));
    row.u64("lf_patch_mismatches", PATCH_MISMATCHES.load(Relaxed));
    row.u64("lf_tpl_cached_templates", TPL_CACHED_TEMPLATES.load(Relaxed));
    row.u64("lf_tpl_cached_macros", TPL_CACHED_MACROS.load(Relaxed));
    row.u64("lf_tpl_warm_hits", TPL_WARM_HITS.load(Relaxed));
    row.u64("lf_tpl_cold_inserts", TPL_COLD_INSERTS.load(Relaxed));
    row.u64("lf_tpl_invalidations", TPL_INVALIDATIONS.load(Relaxed));
    row.u64("lf_tpl_mismatches", TPL_MISMATCHES.load(Relaxed));
    row.u64("lf_tail_chunks", TAIL_CHUNKS.load(Relaxed));
    row.u64("lf_tail_bytes", TAIL_BYTES.load(Relaxed));
    row.u64("lf_tail_q_hwm", TAIL_Q_HWM.load(Relaxed));
    row.u64("lf_tail_stalls", TAIL_STALLS.load(Relaxed));
    row.u64("lf_octree_jobs", OCTREE_JOBS.load(Relaxed));
    row.u64("lf_octree_workers", OCTREE_WORKERS.load(Relaxed));
    row.u64("lf_octree_mismatches", OCTREE_MISMATCHES.load(Relaxed));
}
