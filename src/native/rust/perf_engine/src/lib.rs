//! 60 Hz / 120 Hz native performance modules: safe `no_std` Rust on top of `x4`, split from `engine`
//! as a true sibling crate so edits and unit tests compile in seconds without touching `engine`.
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::missing_docs_in_private_items)]

#[cfg(test)]
extern crate cstubs;

pub mod switches;

// Completed 60 Hz & 120 Hz performance modules (sorted).
#[allow(dead_code, unused_imports)]
pub mod affinity_pages;
#[allow(dead_code, unused_imports)]
pub mod cadence_120;
#[allow(dead_code, unused_imports)]
pub mod cow_save;
#[allow(dead_code, unused_imports)]
pub mod dirty_pages;
#[allow(dead_code, unused_imports)]
pub mod load_fast;
#[allow(dead_code, unused_imports)]
pub mod merkle_resync;
#[allow(dead_code, unused_imports)]
pub mod own_economy;
#[allow(dead_code, unused_imports)]
pub mod own_events;
#[allow(dead_code, unused_imports)]
pub mod own_path;
#[allow(dead_code, unused_imports)]
pub mod own_viewcache;
#[allow(dead_code, unused_imports)]
pub mod own_wakewheel;
#[allow(dead_code, unused_imports)]
pub mod physics_scenes;
#[allow(dead_code, unused_imports)]
pub mod pres_context;
#[allow(dead_code, unused_imports)]
pub mod present_pace;
#[allow(dead_code, unused_imports)]
pub mod rate_cadence;
#[allow(dead_code, unused_imports)]
pub mod resilient_ids;
#[allow(dead_code, unused_imports)]
pub mod script_vm;
#[allow(dead_code, unused_imports)]
pub mod search_index;
#[allow(dead_code, unused_imports)]
pub mod sim_store;
#[allow(dead_code, unused_imports)]
pub mod speculate;
#[allow(dead_code, unused_imports)]
pub mod split_attention;
#[allow(dead_code, unused_imports)]
pub mod traffic_par;

use x4::Row;
use x4::perf_hooks::PresLease;

/// Minimum spare bytes required before appending another perf module's fields to the `BACKGROUND` row.
const ROW_ROOM_GUARD: usize = 192;
/// Bytes a module leaves free behind it, as many as `engine/perf/rows.rs` does: for the count of those left out, which
/// ends the row, and for the row's name and step before it (with 28 X4's log cut that count off, near50f-shots).
const LEFT_OUT_ROOM: usize = 72;

/// Append one module's fields only when `ROW_ROOM_GUARD` bytes stay free, rolling back if it would cut.
/// False: left out.
fn append_if_room(row: &mut Row<'_>, emit: impl FnOnce(&mut Row<'_>)) -> bool {
    if !row.has_room(ROW_ROOM_GUARD) {
        return false;
    }
    let mark = row.mark();
    emit(row);
    row.keep_whole_or_clear(mark, LEFT_OUT_ROOM)
}

/// Put back every site or runtime state owned by all 22 perf modules at gate stop.
pub fn restore_all() -> bool {
    let mut ok = affinity_pages::restore();
    ok &= cadence_120::restore();
    ok &= cow_save::restore();
    ok &= dirty_pages::restore();
    ok &= load_fast::restore();
    ok &= merkle_resync::restore();
    ok &= own_economy::restore();
    ok &= own_events::restore();
    ok &= own_path::restore();
    ok &= own_viewcache::restore();
    ok &= own_wakewheel::restore();
    ok &= physics_scenes::restore();
    ok &= pres_context::restore();
    ok &= present_pace::restore();
    ok &= rate_cadence::restore();
    ok &= resilient_ids::restore();
    ok &= script_vm::restore();
    ok &= search_index::restore();
    ok &= sim_store::restore();
    ok &= speculate::restore();
    ok &= split_attention::restore();
    ok &= traffic_par::restore();
    ok
}

/// Append active perf module telemetry fields to a status row without ever overflowing its budget. How many had no room.
pub fn write_rows(row: &mut Row<'_>) -> u32 {
    let mut left_out = 0;
    let mut part = |emit: fn(&mut Row<'_>)| left_out += u32::from(!append_if_room(row, emit));
    if split_attention::oos_stride::mode() != 0 {
        part(split_attention::oos_stride::fields);
    }
    if pres_context::mode_raw() != 0 {
        part(pres_context::fields);
    }
    part(affinity_pages::fields); // off, it says so where it left the PC alone by itself
    if own_events::mode() != 0 {
        part(own_events::fields);
    }
    if sim_store::mode() != 0 {
        part(sim_store::fields);
    }
    if search_index::mode() != 0 {
        part(search_index::fields);
    }
    if script_vm::mode() != 0 {
        part(script_vm::fields);
    }
    if physics_scenes::mode() != 0 {
        part(physics_scenes::fields);
    }
    if rate_cadence::mode() != 0 {
        part(rate_cadence::fields);
    }
    if dirty_pages::mode() != 0 {
        part(dirty_pages::fields);
    }
    if speculate::mode() != 0 {
        part(speculate::fields);
    }
    if merkle_resync::mode() != 0 {
        part(merkle_resync::fields);
    }
    if load_fast::mode() != 0 {
        part(load_fast::fields);
    }
    if own_path::mode() != 0 {
        part(own_path::fields);
    }
    if traffic_par::mode() != 0 {
        part(traffic_par::fields);
    }
    if own_viewcache::mode() != 0 {
        part(own_viewcache::fields);
    }
    if own_economy::mode() != 0 {
        part(own_economy::fields);
    }
    if own_wakewheel::mode() != 0 {
        part(own_wakewheel::fields);
    }
    if cow_save::mode() != 0 {
        part(cow_save::fields);
    }
    if present_pace::mode() != 0 {
        part(present_pace::fields);
    }
    if cadence_120::mode() != 0 {
        part(cadence_120::fields);
    }
    if split_attention::mode() != 0 {
        part(split_attention::fields);
    }
    if resilient_ids::mode() != 0 {
        part(resilient_ids::fields);
    }
    left_out
}

/// Read the raw `X4MP_PRES_CONTEXT` switch mode (`0` off default, `1` verify, `2` active).
pub fn pres_mode_raw() -> u32 {
    pres_context::mode_raw()
}

/// Acquire the latest published bank lease on the Presentation Thread, if any.
pub fn pres_begin_present() -> Option<PresLease> {
    pres_context::handoff().begin_present().map(|lease| PresLease {
        bank: lease.bank,
        extra_frame: u32::from(lease.extra_frame),
        tick: lease.tick,
    })
}

/// Release the currently pinned bank lease on the Presentation Thread.
pub fn pres_end_present(lease: PresLease) {
    pres_context::handoff().end_present(pres_context::handoff::PresentLease {
        bank: lease.bank,
        tick: lease.tick,
        extra_frame: lease.extra_frame != 0,
    });
}

/// Publish `(bank, tick)` into the presentation handoff without blocking.
pub fn pres_publish_now(bank: u32, tick: u64) -> bool {
    pres_context::handoff().publish_now(bank, tick)
}

/// Record a `UI Move` frame executed on the Presentation Thread.
pub fn pres_record_ui_frame() {
    pres_context::handoff().record_ui_frame();
}

/// Query host L3 topology, cache affinity lane masks, arm optional `load_fast` hooks, and return placement status.
pub fn affinity_init_from_host() -> bool {
    let _ = load_fast::arm();
    affinity_pages::init_from_host().is_assigned()
}

/// Pin the calling thread (`MoveWorker`) to the cached simulation lane; returns `false` when isolation is off.
pub fn affinity_pin_sim_thread() -> bool {
    affinity_pages::pin_sim_thread()
}

/// Pin a parallel simulation helper thread (`PATH_PARALLEL` `JobThread`) strictly to `SIM_MASK` P-cores.
pub fn affinity_pin_sim_worker_thread() -> bool {
    affinity_pages::pin_sim_worker_thread()
}

/// Pin the calling thread to the cached presentation lane; returns `false` when isolation is off.
pub fn affinity_pin_pres_thread() -> bool {
    affinity_pages::pin_pres_thread()
}

/// Pin a background worker thread to the cached background lane (E-cores on hybrid CPUs).
pub fn affinity_pin_bg_thread() -> bool {
    affinity_pages::pin_bg_thread()
}

/// Return the number of dedicated physical simulation worker cores (`SIM_MASK.count_ones()`) when active.
pub fn affinity_sim_worker_core_count() -> u32 {
    affinity_pages::sim_worker_core_count()
}

/// Return cached `X4MP_OWN_WAKEWHEEL` mode (`0` off default, `1` verify, `2` replace).
pub fn owake_mode() -> u32 {
    u32::from(own_wakewheel::mode())
}

/// Observe one live X4 `WakeTreeInsert` OOS wake into the O(1) hierarchical timing wheel when enabled.
pub fn owake_observe_live(entity_key: u64, wake_tick: u64, kind: u16) -> bool {
    own_wakewheel::observe_live_wake(entity_key, wake_tick, kind)
}

/// Return cached `X4MP_OWN_PATH` mode (`0` off default, `1` verify, `2` replace).
pub fn m2_own_path_mode() -> u32 {
    u32::from(own_path::mode())
}

/// Begin capturing one live X4 `path_parallel` pass into OwnPath Design A (`0` when off).
pub fn m2_own_path_begin(tick: u64, dt_us: u32) -> u32 {
    own_path::begin_live_pass(tick, dt_us)
}

/// Stage one live X4 pathing agent into OwnPath Design A's pre-pass snapshot.
pub fn m2_own_path_push_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32) {
    own_path::push_live_agent(rid, sector_id, group_id, cheap);
}

/// Run OwnPath Design A's deterministic parallel solver and verify/commit at a live pass boundary.
pub fn m2_own_path_on_pass(tick: u64, agent_count: u32, pass_us: u64) -> u64 {
    own_path::on_pass(tick, agent_count, pass_us)
}

/// Return cached `X4MP_SIM_STORE` mode (`0` off default, `1` verify, `2` serial, `3` parallel).
pub fn m2_sim_store_mode() -> u32 {
    sim_store::mode()
}

/// Step `SimStore`'s live `LiveSimBridge` at a deterministic game step boundary (`0` when off/skipped).
pub fn m2_sim_store_on_step(tick: u64, dt_us: u32) -> u32 {
    sim_store::on_step(tick, dt_us)
}

/// Return `true` when any M3 module (`X4MP_SEARCH_INDEX` or `X4MP_SCRIPT_VM`) is enabled.
pub fn m3_any_enabled() -> bool {
    search_index::mode() != 0 || script_vm::mode() != 0
}

/// Step enabled M3 modules (`SearchIndex`, `ScriptVM`) at a deterministic game step boundary.
pub fn m3_on_step(tick: u64, dt_us: u32) -> u32 {
    let mut mask = 0u32;
    if search_index::mode() != 0 && search_index::on_step(tick, dt_us) != 0 {
        mask |= 1 << 0;
    }
    if script_vm::mode() != 0 && script_vm::on_step(tick, dt_us) != 0 {
        mask |= 1 << 1;
    }
    mask
}

/// Return `true` when any M5/M6 module (`own_viewcache`..`cadence_120`) is enabled.
pub fn m56_any_enabled() -> bool {
    own_viewcache::mode() != 0
        || own_economy::mode() != 0
        || own_wakewheel::mode() != 0
        || cow_save::mode() != 0
        || present_pace::mode() != 0
        || cadence_120::mode() != 0
}

/// Step enabled M5/M6 modules (`own_viewcache`..`cadence_120`) at a deterministic game step boundary.
pub fn m56_on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32 {
    let mut mask = 0u32;
    if own_viewcache::mode() != 0 && own_viewcache::on_step(tick, dt_us) != 0 {
        mask |= 1 << 0;
    }
    if own_economy::mode() != 0 && own_economy::on_step(tick, dt_us) != 0 {
        mask |= 1 << 1;
    }
    if own_wakewheel::mode() != 0 && own_wakewheel::on_step(tick, dt_us) != 0 {
        mask |= 1 << 2;
    }
    if cow_save::mode() != 0 && cow_save::on_step(tick, dt_us) != 0 {
        mask |= 1 << 3;
    }
    if present_pace::mode() != 0 && present_pace::on_step(tick, dt_us, busy_us) != 0 {
        mask |= 1 << 4;
    }
    if cadence_120::mode() != 0 && cadence_120::on_step(tick, dt_us, busy_us) != 0 {
        mask |= 1 << 5;
    }
    mask
}

/// Return cached `X4MP_SPLIT_ATTENTION` mode (`0` off default, `1` observe, `2` active).
pub fn satt_mode() -> u32 {
    u32::from(split_attention::mode())
}

/// Record one live player's sector and position at `tick` into `split_attention`.
pub fn satt_update_player(slot: u32, sector_id: u32, x: f32, y: f32, z: f32, tick: u64) {
    split_attention::update_player(slot, sector_id, x, y, z, tick);
}

/// Return `true` when `other_slot` is inside `local_slot`'s merged high-attention bubble.
pub fn satt_in_local_bubble(local_slot: u32, other_slot: u32) -> bool {
    split_attention::in_local_bubble(local_slot, other_slot)
}

/// Return `true` when `X4MP_SPLIT_ATTENTION=2` is active and peers currently span `> 1` disjoint bubbles.
pub fn satt_is_split() -> bool {
    split_attention::is_split_active()
}

/// Return the current disjoint bubble count (`0` before first plan).
pub fn satt_bubbles() -> u32 {
    split_attention::bubble_count()
}

/// Return the number of pairwise bubble merge transitions recorded on the latest planned step.
pub fn satt_merges_this_tick() -> u32 {
    split_attention::last_merges_this_tick()
}

/// Return cached `X4MP_OOS_STRIDE` mode (`0` off default, `1` observe, `2` active).
pub fn oos_stride_mode() -> u32 {
    u32::from(split_attention::oos_stride::mode())
}

/// Apply deterministic OOS AI wake staggering (`orig_wake_s` unchanged unless Mode 2 active).
pub fn oos_stagger_wake(
    orig_wake_s: f64,
    step_dt_s: f64,
    sector_rid: u64,
    entity_rid: u64,
    attention: i32,
) -> f64 {
    split_attention::oos_stride::stagger_wake(orig_wake_s, step_dt_s, sector_rid, entity_rid, attention)
}

/// Evaluate deterministic OOS `Sector::Move` tick stride (`true` unless Mode 2 skips off-stride OOS).
pub fn oos_should_tick_sector(tick: u64, sector_rid: u64, attention: i32) -> bool {
    split_attention::oos_stride::should_tick_sector(tick, sector_rid, attention)
}

/// Serialize unit tests that mutate process-wide static module `STATE` across parallel test threads.
#[cfg(test)]
pub(crate) fn with_runtime_lock<R>(body: impl FnOnce() -> R) -> R {
    use core::sync::atomic::{AtomicBool, Ordering};
    static LOCK: AtomicBool = AtomicBool::new(false);
    while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        core::hint::spin_loop();
    }
    struct Guard;
    impl Drop for Guard {
        /// Release the test runtime spinlock on scope exit or panic.
        fn drop(&mut self) {
            LOCK.store(false, Ordering::Release);
        }
    }
    let _guard = Guard;
    body()
}

#[cfg(test)]
mod row_budget_tests {
    use x4::Row;

    use super::{
        append_if_room, cadence_120, cow_save, m3_any_enabled, m3_on_step, m56_any_enabled, m56_on_step,
        own_economy, own_viewcache, own_wakewheel, present_pace, restore_all, script_vm, search_index,
        with_runtime_lock, write_rows,
    };

    /// Verify `append_if_room` skips emitting when fewer than 192 bytes remain so `STATUS_ROW_CUT` cannot fire.
    #[test]
    fn append_if_room_guards_row_budget() {
        let mut small = [0u8; 256];
        let mut row = Row::begin(&mut small);
        row.text("prefix", "ok");
        append_if_room(&mut row, |r| {
            r.u64("pcx", 2);
            r.u64("pcx_pub", 12345);
            r.u64("pcx_pre", 12345);
            r.u64("pcx_ui", 12345);
            r.u64("pcx_drop", 0);
        });
        assert!(row.fits());
        assert!(row.len() < 80);

        let mut tight = [0u8; 192];
        let mut tight_row = Row::begin(&mut tight);
        tight_row.text("a", "b");
        let before = tight_row.len();
        append_if_room(&mut tight_row, |r| {
            r.text("skipped", "too_tight");
        });
        assert_eq!(tight_row.len(), before);
        assert!(tight_row.fits());
    }

    /// Verify M3 `m3_on_step` is a 0-cost no-op when off and runs zero-diff verify and active steps when on.
    #[test]
    fn m3_on_step_off_verify_and_active() {
        with_runtime_lock(|| {
            assert!(restore_all());
            search_index::set_mode(0);
            script_vm::set_mode(0);
            assert!(!m3_any_enabled());
            assert_eq!(m3_on_step(1, 16_667), 0);

            // Verify mode (=1): both SearchIndex and ScriptVM run independent baselines with 0 diffs.
            search_index::set_mode(1);
            script_vm::set_mode(1);
            assert!(m3_any_enabled());
            for tick in 10..16u64 {
                assert_eq!(m3_on_step(tick, 16_667), 0b11);
                // Same-tick duplicate call is idempotent no-op.
                assert_eq!(m3_on_step(tick, 16_667), 0);
            }
            assert!(search_index::live_hooks::verify_checked() >= 24);
            assert_eq!(search_index::live_hooks::verify_diffs(), 0);
            let svm_snap = script_vm::live_bridge::snapshot();
            assert!(svm_snap.v_checked >= 24);
            assert_eq!(svm_snap.v_diffs, 0);

            // Active mode (=2): both serve live queries / AOT hot kernels cleanly.
            search_index::set_mode(2);
            script_vm::set_mode(2);
            for tick in 20..26u64 {
                assert_eq!(m3_on_step(tick, 16_667), 0b11);
            }
            let svm_after = script_vm::live_bridge::snapshot();
            assert!(svm_after.active_steps >= 24);
            assert_eq!(svm_after.v_diffs, 0);

            assert!(restore_all());
            search_index::set_mode(0);
            script_vm::set_mode(0);
        });
    }

    /// Verify M5/M6 `m56_on_step` is a 0-cost no-op when off and advances all 6 modules cleanly in verify/active.
    #[test]
    fn m56_on_step_off_verify_and_active() {
        with_runtime_lock(|| {
            assert!(restore_all());
            own_viewcache::set_mode(0);
            own_economy::set_mode(0);
            own_wakewheel::set_mode(0);
            cow_save::set_mode(0);
            present_pace::set_mode(0);
            cadence_120::set_mode(0);
            assert!(!m56_any_enabled());
            assert_eq!(m56_on_step(1, 16_667, 1_500), 0);

            // Verify mode (=1) across all 6 M5/M6 modules.
            own_viewcache::set_mode(1);
            own_economy::set_mode(1);
            own_wakewheel::set_mode(1);
            cow_save::set_mode(1);
            present_pace::set_mode(1);
            cadence_120::set_mode(1);
            assert!(m56_any_enabled());
            for tick in 100..112u64 {
                assert_eq!(m56_on_step(tick, 16_667, 2_000), 0b11_1111);
                assert_eq!(m56_on_step(tick, 16_667, 2_000), 0);
            }

            // Active mode (=2) across all 6 M5/M6 modules.
            own_viewcache::set_mode(2);
            own_economy::set_mode(2);
            own_wakewheel::set_mode(2);
            cow_save::set_mode(2);
            present_pace::set_mode(2);
            cadence_120::set_mode(2);
            for tick in 120..128u64 {
                assert_eq!(m56_on_step(tick, 16_667, 1_800), 0b11_1111);
            }

            // Status row with all M3 + M5/M6 modules active never overflows 2048-byte budget.
            search_index::set_mode(2);
            script_vm::set_mode(2);
            let mut full = [0u8; 2048];
            let mut row = Row::begin(&mut full);
            write_rows(&mut row);
            assert!(row.fits());
            let len = row.finish();
            let text = core::str::from_utf8(&full[..len]).expect("ascii");
            assert!(text.contains("sidx_mode=2"), "row={text}");
            assert!(text.contains("svm_mode=2"), "row={text}");
            assert!(text.contains("ovc_v_mismatch=0"), "row={text}");
            assert!(text.contains("oecon_v_mismatch=0"), "row={text}");
            assert!(text.contains("owake_v_mismatch=0"), "row={text}");
            assert!(text.contains("csave_v_mismatch=0"), "row={text}");

            assert!(restore_all());
            search_index::set_mode(0);
            script_vm::set_mode(0);
            own_viewcache::set_mode(0);
            own_economy::set_mode(0);
            own_wakewheel::set_mode(0);
            cow_save::set_mode(0);
            present_pace::set_mode(0);
            cadence_120::set_mode(0);
        });
    }
}
