//! Reset the first group's session counters in the order seen by the other passes.
use x4::c::Opaque;
use x4::{Address, Ordering};

use super::super::c_api;
use super::super::state::STATE;
use super::super::types::{CALLS, SITES, STANDINS, stop};

/// Clear the shared frame and selection state. The early tick and join totals survive a rearm.
fn cameras() {
    c_api::clear_first_toggle();
    c_api::clear_install_times();
    c_api::clear_first_counts();
    c_api::set_tick(u64::MAX);
    c_api::clear_failures();
    c_api::set_restored(0);
    c_api::clear_first_ancestors();
    for i in 0..CALLS {
        c_api::clear_stub_count(i);
    }
    c_api::set_installed_groups(0);
    STATE.effect_rows.store(0, Ordering::Relaxed);
    STATE.second_buffer.set(0);
    c_api::clear_second_view();
    c_api::clear_second_updates();
    STATE.second_key.set(0);
    c_api::set_second_id(0);
    c_api::clear_skipped();
    c_api::clear_sector_pair();
    c_api::reset_picks();
    c_api::pick_rows_set(0, 0);
    for i in 0..SITES as u32 {
        c_api::clear_site_picks(i);
    }
}

/// Clear shape, mining and diagnostic accumulators. Only the jump completion array is cleared here.
fn diagnostics() {
    STATE.shape_count.swap(-1, Ordering::SeqCst);
    STATE.shape_native.store(0, Ordering::Relaxed);
    STATE.shape_far.store(0, Ordering::Relaxed);
    STATE.shape_near.store(0, Ordering::Relaxed);
    STATE.shape_unmapped.store(0, Ordering::Relaxed);
    STATE.shape_aligned.store(0, Ordering::Relaxed);
    STATE.probe_crystal_far.store(0, Ordering::Relaxed);
    STATE.repair_boxes.store(0, Ordering::Relaxed);
    STATE.repair_apart.store(0, Ordering::Relaxed);
    STATE.repair_x4.store(0, Ordering::Relaxed);
    STATE.repair_ours.store(0, Ordering::Relaxed);
    for count in STATE.place_asked.iter().chain(&STATE.place_apart) {
        count.store(0, Ordering::Relaxed);
    }
    STATE.place_x4.store(0, Ordering::Relaxed);
    STATE.place_ours.store(0, Ordering::Relaxed);
    STATE.trade_bays.store(0, Ordering::Relaxed);
    STATE.trade_apart.store(0, Ordering::Relaxed);
    STATE.trade_x4.store(0, Ordering::Relaxed);
    STATE.trade_rest.store(0, Ordering::Relaxed);
    STATE.place_none.store(0, Ordering::Relaxed);
    STATE.place_helper.store(0, Ordering::Relaxed);
    STATE.xs_players.store(0, Ordering::Relaxed);
    STATE.xs_targets.store(0, Ordering::Relaxed);
    STATE.xs_far.store(0, Ordering::Relaxed);
    STATE.xs_near.store(0, Ordering::Relaxed);
    STATE.mining_foreign.store(0, Ordering::Relaxed);
    STATE.mining_near_count.store(0, Ordering::Relaxed);
    STATE.mining_calls.store(0, Ordering::Relaxed);
    c_api::set_stop(stop::GENERAL);
    c_api::clear_probes();
    c_api::clear_jump_done();
    STATE.hw_rows.store(0, Ordering::Relaxed);
    STATE.hw_to.set(0);
    STATE.hw_from.set(0);
    STATE.hw_speed_unmapped.store(0, Ordering::Relaxed);
    STATE.hw_speed_keyed.store(0, Ordering::Relaxed);
    c_api::set_uncovered_ticks(0);
    c_api::set_uncovered(0);
    STATE.shape_unkeyed.store(0, Ordering::Relaxed);
    STATE.sound_seeds.store(0, Ordering::Relaxed);
}

/// Reset the fill, traffic, region and effect passes before the field store readers.
fn passes() {
    STATE.fill_view.set(0);
    STATE.fill_spawned.store(0, Ordering::Relaxed);
    STATE.fill_nodes.store(0, Ordering::Relaxed);
    STATE.fill_cells.store(0, Ordering::Relaxed);
    STATE.fill_frames.store(0, Ordering::Relaxed);
    c_api::reset_traffic_rows();
    c_api::reset_traffic_pass();
    c_api::reset_traffic_keep();
    STATE.rsim.set(0);
    STATE.rsim_view.set(Address::NULL);
    STATE.rsim_object.set(Address::NULL);
    STATE.rsim_effects.store(0, Ordering::Relaxed);
    STATE.rsim_moved.store(0, Ordering::Relaxed);
    STATE.rsim_parents.store(0, Ordering::Relaxed);
    STATE.rsim_max.set(0.0);
    STATE.rsim_zones.store(0, Ordering::Relaxed);
    STATE.rsim_zone_calls.store(0, Ordering::Relaxed);
    STATE.effect_views.set(0);
    STATE.ev_moved.store(0, Ordering::Relaxed);
    STATE.ev_calls.store(0, Ordering::Relaxed);
    STATE.fill_views.set(0);
    STATE.fill_points.set(0);
    STATE.fv_foreign.store(0, Ordering::Relaxed);
    STATE.fv_highways.store(0, Ordering::Relaxed);
    STATE.fv_keeps.store(0, Ordering::Relaxed);
    STATE.fv_highway.set(0);
    STATE.fv_thread.set(0);
    c_api::reset_field_scan();
    c_api::reset_quiet_cells();
}

/// Keep the store allocation and its lifetime counters across sessions.
fn stores() {
    STATE.field_stores.set(0);
    STATE.fs_reader.set(0);
    STATE.fs_reader_held.set(0);
    STATE.fs_reader_yields.store(0, Ordering::Relaxed);
    STATE.fs_reader_passes.store(0, Ordering::Relaxed);
    STATE.fs_current.set(0);
    STATE.fs_cluster_id.set(0);
    STATE.fs_relisted.store(0, Ordering::Relaxed);
    STATE.fs_failed.store(0, Ordering::Relaxed);
    STATE.fs_unloads.store(0, Ordering::Relaxed);
    STATE.fs_returns.store(0, Ordering::Relaxed);
    STATE.fs_skips.store(0, Ordering::Relaxed);
    STATE.fs_passes.store(0, Ordering::Relaxed);
    STATE.fs_made.store(0, Ordering::Relaxed);
}

/// Reset once, only after page setup, stub writing and unwind registration succeeded.
pub fn session() {
    cameras();
    diagnostics();
    passes();
    stores();
    STATE.standins_max.set(2);
    STATE.standins_armed.set(0);
    STATE.more.store(0, Ordering::Relaxed);
    STATE.k_next.set([0; STANDINS]);
    for i in 0..STANDINS {
        STATE.vp_sector.set_at(i, Opaque::of_value(0));
    }
}
