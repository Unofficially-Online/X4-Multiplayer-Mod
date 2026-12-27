//! Start a mesh session with the existing C lock, rings and callback slots.
use super::types::{ARRIVED, ASYNC, GATE_WAIT, IDLE, NATIVE, SYNC};
use super::{c_api as c, receipt_update};

/// Reset the join's handover and the worker's view of the gate.
fn worker() {
    c::joining.set(0);
    c::deferred.set(0);
    c::held.set(0);
    c::busy_now.set(0);
    c::closed.set(0);
    c::gate.set(GATE_WAIT);
    c::deferred_sequence.set(0);
    c::join_sequence.set(0);
    c::join_tick.set(0);
    c::held_id.set(0);
    c::set_busy(None);
    c::game_time.set(0.0);
    c::join_count.set(0);
    c::clear_failures();
    c::clear_rows();
    c::thread_state.set(NATIVE);
}

/// Clear per-session statistics in the order of the native assignments.
fn builds() {
    c::held_deferred.set(0);
    c::deferrals.set(0);
    c::waited.set(0);
    c::free_builds.set(0);
    c::join_builds.set(0);
    c::regenerated.set(0);
    c::generated.set(0);

    c::max_pending.set(0);
    c::last_pending.set(0);
    c::max_build_us.set(0);
    c::build_us.set(0);
    c::max_join_us.set(0);
    c::join_us.set(0);
    c::join_passes.set(0);
    c::joins.set(0);

    c::gone.set(0);
    c::ended.set(0);
    c::released.set(0);
    c::pre_gate.set(0);
    c::gated.set(0);
    c::unkeyed.set(0);
    c::receipt_builds.set(0);
    c::tls_missing.set(0);
    c::tls_inits.set(0);
    c::tls_set.set(0);
}

/// Drop the previous session's timing, tile and hot-join window observations.
fn estimates() {
    c::max_gather_us.set(0);
    c::gather_total_us.set(0);
    c::max_stall_us.set(0);
    c::stall_us.set(0);
    c::stalls.set(0);
    c::async_inline.set(0);
    c::async_builds.set(0);

    c::wait_us.set(0);
    c::resets.set(0);
    c::flushed.set(0);
    c::max_k.set(0);
    c::tiles_failed.set(0);
    c::tiles_skipped.set(0);
    c::tiles_dropped.set(0);
    c::tiles_swapped.set(0);
    c::merges.set(0);
    c::merged.set(0);
    c::win_on.set(0);
    c::win_until.set(0);
    c::win_from.set(0);
}

/// Forget previous readiness without changing the configured release rule.
fn agreement() {
    c::ready_take.set(0);
    c::ag_take.set(0);
    c::clear_ready();
    c::clear_seen();
    c::agree_reports.set(0);
    c::agree_admissions.set(0);
    c::agree_unheard.set(0);
    c::agree_capped.set(0);
    c::agree_max_wait.set(0);
    c::agree_wait.set(0);
    c::agreements.set(0);
    c::agree_flushed.set(0);
    c::agree_silent.set(0);
}

/// Keep the configured model, the diagnostics and the allocated events across an arming.
pub fn reset() {
    worker();
    builds();
    estimates();
    agreement();
    c::free_tiles();
    c::clear_build();
    c::pose_failed.set(0);
    c::pose_parts.set(0);
    c::pose_links.set(0);
    c::gathers_native.set(0);
    c::gathers.set(0);
    c::reset_queue(IDLE);
    c::set_gather_thread(0);
    c::receipt.set(0xcbf29ce484222325);
    c::restored.set(0);
    receipt_update::forget();
}

/// Begin open. A gated mode waits for the worker's first arrival or the loading gate.
pub fn begin(mode: i32) {
    c::mode.set(mode);
    c::closed.set(0);
    c::gate.set(if matches!(mode, SYNC | ASYNC) { GATE_WAIT } else { ARRIVED });
    if let Some(event) = c::open_event() {
        event.set();
    }
}
