//! Reset only the fields the UI thread owns at arming. Replay totals and the prior drain flag survive.
use super::types::{NEVER, NOCT_LEAVE_COUNTS};
use super::{c_api as c, snapshots_track};

/// Discard hot-join marks, outstanding waits and the admission summary.
fn admission() {
    c::mark_count.set(0);
    c::marked_hides.set(0);
    c::wait_count.set(0);
    c::shown_added_total.set(0);
    c::set_wait_left(0);
    c::set_waited_ms(0);
    c::reset_native();
    c::set_hold(0);
    c::extra_count.set(0);
    c::set_sweep(0);
    for i in 0..NOCT_LEAVE_COUNTS {
        c::entry(&c::swept, i).set(0);
    }
}

/// Reset the worker gate and the two timing summaries.
fn worker() {
    c::set_drained(0);
    c::set_joining(0);
    c::set_deferred(0);
    c::set_held(0);
    c::set_busy(0);
    c::set_closed(0);
    c::clear_failures();
    c::clear_rows();
    c::waited_total.set(0);
    c::set_max_build_us(0);
    c::build_duration.set(0);
    c::free_total.set(0);
    c::joined_total.set(0);
    c::deferred_total.set(0);
    c::build_total.set(0);
    c::pop_total.set(0);
    c::held_deferred_total.set(0);
    c::asks_held_total.set(0);
    c::set_max_pending(0);
    c::set_last_pending(0);
    c::set_max_join_us(0);
    c::join_duration.set(0);
    c::pass_total.set(0);
    c::join_total.set(0);
}

/// Clear the record table, leaving the inactive sections of the pointer and invalidation rings alone.
fn visibility() {
    c::inline_total.set(0);
    c::unrecorded_total.set(0);
    c::stale_total.set(0);
    c::invalidated_total.set(0);
    c::rerequest_total.set(0);
    c::view_ask_total.set(0);
    c::hide_total.set(0);
    c::published_total.set(0);
    c::requested.set(0);
    c::set_drain_us(0);
    c::max_hidden.set(0);
    c::max_records.set(0);
    c::postponed_total.set(0);
    c::set_max_inline_us(0);
    c::inline_duration.set(0);
    c::clear_table(&c::records);
    super::records_apply::bloom_clear();
    super::builds_track::building_clear();
    super::apart_track::reset();
    c::live.set(0);
    c::record_count.set(0);
    c::hidden_count.set(0);
    c::next_due.set(NEVER);
    c::set_visible_tick(0);
    c::set_inval_count(0);
    c::set_serial(0);
    c::generation.set(0);
    c::set_restored(0);
}

/// Return the receipt, report windows and lookup cursors to their boot values.
fn agreement() {
    c::clear_table(&c::order);
    c::clear_table(&c::slot_reports);
    c::fresh_count.set(0);
    c::set_unheard(0);
    c::set_held_id(0);
    c::set_max_wait(0);
    c::set_reports(0);
    c::set_local_records(0);
    c::agreed_total.set(0);
    c::local_w.set(0);
    c::set_shown_index(0);
    c::next_index.set(0);
    c::silent.set(0);
    c::keys_hash.set(0xcbf2_9ce4_8422_2325);
    c::set_enumerated(0);
    c::set_held_flag(0);
    c::frame_count.set(0);
    c::clear_looks();
    c::look_overflow.set(0);
}

/// Drop every captured allocation and forget both threads' most recent views.
fn snapshots() {
    snapshots_track::clear();
    c::set_snap_us(0);
    c::set_max_parts(0);
    c::set_snap_waits(0);
    c::set_snap_live(0);
    super::builds_track::unwanted_clear();
    c::set_snap_used(0);
    c::set_snap_gone(0);
    c::set_snap_captured(0);
    c::set_snap_dropped(0);
    c::set_max_capture_us(0);
    c::reset_builder_view();
    c::set_main_view(-1);
}

/// Called with the C lock held by the installer, or with no active users by the tests.
pub fn reset() {
    admission();
    worker();
    visibility();
    agreement();
    snapshots();
}
