//! Navigation octree diagnostics in the same sections and order as the gate's status row.
use x4::Row;

use super::types::{AGREED, DEADLINE, OBSERVE, SYNC};
use super::{builds_track, c_api};

/// The name used for mode, including the fallback for an unknown value.
fn mode_name() -> &'static str {
    match c_api::mode() {
        AGREED => "agreed",
        DEADLINE => "deadline",
        SYNC => "sync",
        OBSERVE => "observe",
        _ => "off",
    }
}

/// Mode and frame, followed by build and join times.
fn builds(row: &mut Row<'_>) {
    row.text("mode", mode_name());
    row.int("installed", c_api::installed());
    row.u64("frame", c_api::issued());
    row.uint("delay", if c_api::mode() == DEADLINE { c_api::delay() } else { 0 });
    row.u64("pops", c_api::pops());
    row.u64("builds", c_api::builds());
    row.u64("join_builds", c_api::join_builds());
    row.u64("free_builds", c_api::free_builds());
    row.u64("deferrals", c_api::deferrals());
    row.u64("waited", c_api::waited());
    row.u64("build_us", c_api::build_us());
    row.u64("max_build_us", c_api::max_build_us());
    row.u64("joins", c_api::joins());
    row.u64("join_passes", c_api::join_passes());
    row.u64("join_us", c_api::join_us());
    row.u64("max_join_us", c_api::max_join_us());
    row.u64("last_pending", c_api::last_pending());
    row.u64("max_pending", c_api::max_pending());
    row.u64("held_deferred", c_api::held_deferred());
    row.u64("asks_held", c_api::asks_held());
}

/// Visibility, assignment, agreement and per-frame lookup counts.
fn records(row: &mut Row<'_>) {
    row.int("held", c_api::held());
    row.int("closed", c_api::closed());
    row.u64("requested", c_api::requested.get());
    row.u64("published", c_api::published());
    row.uint("records", c_api::record_count.get());
    row.uint("live", c_api::live.get());
    row.u64("max_records", c_api::max_records.get());
    row.uint("hidden", c_api::hidden_count.get());
    row.u64("max_hidden", c_api::max_hidden.get());
    row.u64("hides", c_api::hides());
    row.u64("rerequests", c_api::rerequests());
    row.u64("invalidations", c_api::invalidations());
    row.u64("stale", c_api::stale());
    row.u64("unrecorded", c_api::unrecorded());
    row.u64("inline", c_api::inline());
    row.u64("inline_us", c_api::inline_us());
    row.u64("max_inline_us", c_api::max_inline_us());
    row.u64("postponed", c_api::postponed());
    row.u64("drain_us", c_api::drain_us());
    row.u64("assigned", c_api::next_index.get());
    row.u64("shown", c_api::shown_index());
    row.u64("agreed", c_api::agreed_total.get());
    row.u64("waiting", c_api::next_index.get().wrapping_sub(c_api::shown_index()));
    row.u64("local", c_api::local_records());
    row.u64("reports", c_api::reports());
    row.u64("max_wait", c_api::max_wait());
    row.hex("silent", c_api::silent.get());
    row.u64("unheard", c_api::unheard());
    row.i64("looks", c_api::looks());
    row.u64("look_overflow", c_api::look_overflow.get());
}

/// Snapshot counts, thread views, stage and failures.
fn snapshots(row: &mut Row<'_>) {
    row.int("snapshot", c_api::snapshot());
    row.uint("snaps", c_api::snap_count());
    row.u64("snap_captured", c_api::snap_captured());
    row.u64("snap_gone", c_api::snap_gone());
    row.u64("snap_used", c_api::snap_used());
    row.u64("snap_live", c_api::snap_live());
    row.u64("snap_unwanted", builds_track::unwanted());
    row.u64("snap_waits", c_api::snap_waits());
    row.u64("snap_dropped", c_api::snap_dropped());
    row.u64("snap_parts", c_api::snap_max_parts());
    row.u64("snap_us", c_api::snap_us());
    row.u64("max_snap_us", c_api::snap_max_us());
    row.int("builder_view", c_api::builder_view());
    row.int("main_view", c_api::main_view());
    row.i64("rows", c_api::rows());
    row.int("restored", c_api::restored());
    row.ctext("stage", c_api::stage());
    row.i64("failures", c_api::failures());
}

/// Append the optional join and replay groups only when each fits whole, under the caller's lock.
pub fn write(row: &mut Row<'_>) {
    builds(row);
    records(row);
    snapshots(row);
    if row.fits() {
        let mark = row.mark();
        row.key("join_native");
        row.append_u64(c_api::join_native_records());
        row.append_text(":");
        row.append_u64(c_api::join_waited_ms());
        row.append_text(":");
        row.append_u64(c_api::join_wait_left());
        row.append_text(":");
        row.append_u64(c_api::join_shown_added());
        row.keep_whole(mark, 0);
    }
    if row.fits() {
        let mark = row.mark();
        row.int("view_ask", c_api::view_ask_done());
        row.u64("display_asks", c_api::view_asks());
        row.keep_whole(mark, 0);
    }
    super::models_track::write(row);
    if super::apart_track::on() && row.fits() {
        let mark = row.mark();
        row.int("apart", 1);
        row.keep_whole(mark, 0);
    }
    if c_api::adapt_replay() != 0 && row.fits() {
        let mark = row.mark();
        row.key("replay_inline");
        row.append_u64(c_api::replay_inline());
        row.append_text(":");
        row.append_u64(c_api::replay_unbuilt());
        row.append_text(":");
        row.append_u64(c_api::replay_inline_us());
        row.keep_whole(mark, 0);
    }
}
