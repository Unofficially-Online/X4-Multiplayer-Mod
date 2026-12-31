//! Safe bridge from `engine` to the sibling `perf_engine` crate through `gate`'s `x4perf_*` shims.
//! Keeps `engine` decoupled from `perf_engine` so edits to `perf_engine` never recompile `engine`.
use core::ffi::c_void;

use crate::Row;

/// ABI-stable presentation bank lease passed across the `x4perf_*` sibling bridge.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresLease {
    /// Bank index pinned for the duration of this render/UI frame.
    pub bank: u32,
    /// Non-zero when this frame re-presents the same tick as the prior frame.
    pub extra_frame: u32,
    /// Simulation step tick represented by `bank`.
    pub tick: u64,
}

unsafe extern "C" {
    fn x4perf_restore_all() -> u32;
    fn x4perf_write_rows(row: *mut c_void) -> u32;
    fn x4perf_pres_mode_raw() -> u32;
    fn x4perf_pres_begin_present(out: *mut PresLease) -> u32;
    fn x4perf_pres_end_present(bank: u32, tick: u64, extra_frame: u32);
    fn x4perf_pres_publish_now(bank: u32, tick: u64) -> u32;
    fn x4perf_pres_record_ui_frame();
    fn x4perf_affinity_init_from_host() -> u32;
    fn x4perf_affinity_pin_sim_thread() -> u32;
    fn x4perf_affinity_pin_sim_worker_thread() -> u32;
    fn x4perf_affinity_pin_pres_thread() -> u32;
    fn x4perf_affinity_pin_bg_thread() -> u32;
    fn x4perf_affinity_sim_worker_core_count() -> u32;
    fn x4perf_owake_mode() -> u32;
    fn x4perf_owake_observe_live(entity_key: u64, wake_tick: u64, kind: u32) -> u32;
    fn x4perf_m2_own_path_mode() -> u32;
    fn x4perf_m2_own_path_begin(tick: u64, dt_us: u32) -> u32;
    fn x4perf_m2_own_path_push_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32);
    fn x4perf_m2_own_path_on_pass(tick: u64, agent_count: u32, pass_us: u64) -> u64;
    fn x4perf_m2_sim_store_mode() -> u32;
    fn x4perf_m2_sim_store_on_step(tick: u64, dt_us: u32) -> u32;
    fn x4perf_m3_any_enabled() -> u32;
    fn x4perf_m3_on_step(tick: u64, dt_us: u32) -> u32;
    fn x4perf_m56_any_enabled() -> u32;
    fn x4perf_m56_on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32;
    fn x4perf_satt_mode() -> u32;
    fn x4perf_satt_update_player(slot: u32, sector_id: u32, x: f32, y: f32, z: f32, tick: u64);
    fn x4perf_satt_in_local_bubble(local_slot: u32, other_slot: u32) -> u32;
    fn x4perf_satt_is_split() -> u32;
    fn x4perf_satt_merges_this_tick() -> u32;
    fn x4perf_oos_stride_mode() -> u32;
    fn x4perf_oos_stagger_wake(
        orig_wake_s: f64,
        step_dt_s: f64,
        sector_rid: u64,
        entity_rid: u64,
        attention: i32,
    ) -> f64;
    fn x4perf_oos_should_tick_sector(tick: u64, sector_rid: u64, attention: i32) -> u32;
}

/// Put back every site and runtime state owned by `perf_engine` at gate stop.
pub fn restore_all() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_restore_all` with matching C ABI.
    unsafe { x4perf_restore_all() != 0 }
}

/// Append active `perf_engine` module telemetry fields to a perf status row.
pub fn write_rows(row: &mut Row<'_>) -> u32 {
    let ptr = core::ptr::from_mut(row).cast::<c_void>();
    // SAFETY: `ptr` points to a valid exclusively borrowed `Row` for the duration of the synchronous call.
    unsafe { x4perf_write_rows(ptr) }
}

/// Read the raw `X4MP_PRES_CONTEXT` switch mode (`0` off default, `1` verify, `2` active).
pub fn pres_mode_raw() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_pres_mode_raw` with matching C ABI.
    unsafe { x4perf_pres_mode_raw() }
}

/// Acquire the latest published bank lease on the Presentation Thread, if any.
pub fn pres_begin_present() -> Option<PresLease> {
    let mut lease = PresLease { bank: u32::MAX, extra_frame: 0, tick: 0 };
    // SAFETY: `&mut lease` is a valid aligned pointer to `PresLease` for the synchronous call.
    let ok = unsafe { x4perf_pres_begin_present(&mut lease) };
    (ok != 0).then_some(lease)
}

/// Release the currently pinned bank lease on the Presentation Thread.
pub fn pres_end_present(lease: PresLease) {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_pres_end_present` with matching C ABI.
    unsafe { x4perf_pres_end_present(lease.bank, lease.tick, lease.extra_frame) }
}

/// Publish `(bank, tick)` into the presentation handoff without blocking.
pub fn pres_publish_now(bank: u32, tick: u64) -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_pres_publish_now` with matching C ABI.
    unsafe { x4perf_pres_publish_now(bank, tick) != 0 }
}

/// Record a `UI Move` frame executed on the Presentation Thread.
pub fn pres_record_ui_frame() {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_pres_record_ui_frame` with matching C ABI.
    unsafe { x4perf_pres_record_ui_frame() }
}

/// Query host L3 topology, cache affinity lane masks, and return whether a placement was assigned.
pub fn init_from_host() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_init_from_host` with matching C ABI.
    unsafe { x4perf_affinity_init_from_host() != 0 }
}

/// Pin the calling thread (`MoveWorker`) to the cached simulation lane; returns `false` when isolation is off.
pub fn pin_sim_thread() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_pin_sim_thread` with matching C ABI.
    unsafe { x4perf_affinity_pin_sim_thread() != 0 }
}

/// Pin a parallel simulation helper thread (`PATH_PARALLEL` `JobThread`) strictly to `SIM_MASK` P-cores.
pub fn pin_sim_worker_thread() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_pin_sim_worker_thread` with matching C ABI.
    unsafe { x4perf_affinity_pin_sim_worker_thread() != 0 }
}

/// Pin the calling thread to the cached presentation lane; returns `false` when isolation is off.
pub fn pin_pres_thread() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_pin_pres_thread` with matching C ABI.
    unsafe { x4perf_affinity_pin_pres_thread() != 0 }
}

/// Pin a background worker thread (`perf/background` pool workers `1..N`) to the cached background lane.
pub fn pin_bg_thread() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_pin_bg_thread` with matching C ABI.
    unsafe { x4perf_affinity_pin_bg_thread() != 0 }
}

/// Return the number of dedicated physical simulation worker cores (`SIM_MASK.count_ones()`) when active (`0` off).
pub fn sim_worker_core_count() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_affinity_sim_worker_core_count` with matching C ABI.
    unsafe { x4perf_affinity_sim_worker_core_count() }
}

/// Read the cached `X4MP_OWN_WAKEWHEEL` mode (`0` off default, `1` verify, `2` replace).
pub fn owake_mode() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_owake_mode` with matching C ABI.
    unsafe { x4perf_owake_mode() }
}

/// Observe one live X4 `WakeTreeInsert` OOS wake into the O(1) hierarchical timing wheel when enabled.
pub fn owake_observe_live(entity_key: u64, wake_tick: u64, kind: u16) -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_owake_observe_live` with matching C ABI.
    unsafe { x4perf_owake_observe_live(entity_key, wake_tick, u32::from(kind)) != 0 }
}

/// Read the cached `X4MP_OWN_PATH` switch mode (`0` off default, `1` verify, `2` active).
pub fn m2_own_path_mode() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_own_path_mode` with matching C ABI.
    unsafe { x4perf_m2_own_path_mode() }
}

/// Begin capturing one live X4 pathing pass for OwnPath Design A; returns `0` when off.
pub fn m2_own_path_begin(tick: u64, dt_us: u32) -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_own_path_begin` with matching C ABI.
    unsafe { x4perf_m2_own_path_begin(tick, dt_us) }
}

/// Stage one live X4 pathing agent into OwnPath Design A's pre-pass snapshot.
pub fn m2_own_path_push_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32) {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_own_path_push_agent` with matching C ABI.
    unsafe { x4perf_m2_own_path_push_agent(rid, sector_id, group_id, cheap) }
}

/// Execute OwnPath Design A's deterministic solver and verify/commit at a live X4 pass boundary.
pub fn m2_own_path_on_pass(tick: u64, agent_count: u32, pass_us: u64) -> u64 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_own_path_on_pass` with matching C ABI.
    unsafe { x4perf_m2_own_path_on_pass(tick, agent_count, pass_us) }
}

/// Read the cached `X4MP_SIM_STORE` switch mode (`0` off default, `1` verify, `2` serial, `3` parallel).
pub fn m2_sim_store_mode() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_sim_store_mode` with matching C ABI.
    unsafe { x4perf_m2_sim_store_mode() }
}

/// Step `SimStore`'s live `LiveSimBridge` at a deterministic game step boundary (`0` when off/skipped).
pub fn m2_sim_store_on_step(tick: u64, dt_us: u32) -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m2_sim_store_on_step` with matching C ABI.
    unsafe { x4perf_m2_sim_store_on_step(tick, dt_us) }
}

/// Return `true` when any M3 module (`X4MP_SEARCH_INDEX` or `X4MP_SCRIPT_VM`) is enabled.
pub fn m3_any_enabled() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m3_any_enabled` with matching C ABI.
    unsafe { x4perf_m3_any_enabled() != 0 }
}

/// Step enabled M3 modules (`SearchIndex`, `ScriptVM`) at a deterministic game step boundary.
pub fn m3_on_step(tick: u64, dt_us: u32) -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m3_on_step` with matching C ABI.
    unsafe { x4perf_m3_on_step(tick, dt_us) }
}

/// Return `true` when any M5/M6 module (`own_viewcache`..`cadence_120`) is enabled.
pub fn m56_any_enabled() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m56_any_enabled` with matching C ABI.
    unsafe { x4perf_m56_any_enabled() != 0 }
}

/// Step enabled M5/M6 modules (`own_viewcache`..`cadence_120`) at a deterministic game step boundary.
pub fn m56_on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_m56_on_step` with matching C ABI.
    unsafe { x4perf_m56_on_step(tick, dt_us, busy_us) }
}

/// Read the cached `X4MP_SPLIT_ATTENTION` switch mode (`0` off default, `1` observe, `2` active).
pub fn satt_mode() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_satt_mode` with matching C ABI.
    unsafe { x4perf_satt_mode() }
}

/// Record one live player's sector and position at `tick` for split-attention bubble planning.
pub fn satt_update_player(slot: u32, sector_id: u32, x: f32, y: f32, z: f32, tick: u64) {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_satt_update_player` with matching C ABI.
    unsafe { x4perf_satt_update_player(slot, sector_id, x, y, z, tick) }
}

/// Return `true` when `other_slot` belongs to `local_slot`'s merged high-attention bubble.
pub fn satt_in_local_bubble(local_slot: u32, other_slot: u32) -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_satt_in_local_bubble` with matching C ABI.
    unsafe { x4perf_satt_in_local_bubble(local_slot, other_slot) != 0 }
}

/// Return `true` when `X4MP_SPLIT_ATTENTION=2` is active and peers currently occupy `> 1` disjoint bubbles.
pub fn satt_is_split() -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_satt_is_split` with matching C ABI.
    unsafe { x4perf_satt_is_split() != 0 }
}

/// Return the number of pairwise bubble merges observed on the latest planned step.
pub fn satt_merges_this_tick() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_satt_merges_this_tick` with matching C ABI.
    unsafe { x4perf_satt_merges_this_tick() }
}

/// Read the cached `X4MP_OOS_STRIDE` switch mode (`0` off default, `1` observe, `2` active).
pub fn oos_stride_mode() -> u32 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_oos_stride_mode` with matching C ABI.
    unsafe { x4perf_oos_stride_mode() }
}

/// Apply deterministic OOS AI timed-wake staggering (`orig_wake_s` unchanged unless Mode 2 active).
pub fn oos_stagger_wake(
    orig_wake_s: f64,
    step_dt_s: f64,
    sector_rid: u64,
    entity_rid: u64,
    attention: i32,
) -> f64 {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_oos_stagger_wake` with matching C ABI.
    unsafe { x4perf_oos_stagger_wake(orig_wake_s, step_dt_s, sector_rid, entity_rid, attention) }
}

/// Evaluate deterministic OOS `Sector::Move` tick stride (`true` unless Mode 2 skips off-stride OOS).
pub fn oos_should_tick_sector(tick: u64, sector_rid: u64, attention: i32) -> bool {
    // SAFETY: `gate` (or `cstubs` in unit tests) provides `x4perf_oos_should_tick_sector` with matching C ABI.
    unsafe { x4perf_oos_should_tick_sector(tick, sector_rid, attention) != 0 }
}
