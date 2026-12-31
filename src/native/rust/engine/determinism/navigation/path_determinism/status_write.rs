//! The PATH_DETERMINISM status row (C: path_det_status_players, path_det_status).
use x4::{Ordering, Row};

use super::hashes_compute::HASH_V;
use super::state::STATE;

/// The ships walked while they ride as a highway's traffic, in the last walk and in all (0 while players fly on
/// highways: they are left out again): whole or not at all.
fn riders(row: &mut Row<'_>) {
    let mark = row.mark();
    row.key("riders");
    row.append_uint(STATE.walk.riders.get());
    row.append_text("/");
    row.append_u64(STATE.stamping.riders_total.get());
    row.keep_whole_or_clear(mark, 0);
}

/// The players walked and the fast steps' counters: a part whole or not at all.
fn players(row: &mut Row<'_>) {
    let mark = row.mark();
    row.key("players");
    row.append_uint(STATE.stamping.players_last.get());
    row.append_text("/");
    row.append_u64(STATE.stamping.players_total.get());
    row.int("hash_v", HASH_V);
    row.int("fast", STATE.switches.fast.load(Ordering::Relaxed));
    row.u64("created_only", STATE.keys.created_only.get());
    row.u64("check_keys", STATE.keys.checked.get());
    row.u64("key_mismatches", STATE.keys.mismatches.get());
    row.u64("direct", STATE.stamping.direct.get());
    row.u64("direct_would", STATE.stamping.direct_would.get());
    row.u64("scope_changed", STATE.stamping.scope_changed.get());
    row.keep_whole_or_clear(mark, 0);
    let mode = STATE.walk.collect.get();
    if mode != 0 {
        let mark = row.mark();
        row.uint("collect", mode);
        row.u64("retain", STATE.walk.retained.get());
        let saved = if mode == 1 { STATE.walk.retained.get() } else { 0 };
        row.u64("seq_bytes_saved", saved.wrapping_mul(size_of::<super::types::Member>() as u64));
        row.u64("collect_mismatch", STATE.walk.mismatches.get());
        row.keep_whole_or_clear(mark, 0);
    }
}

/// path_determinism_status: armed, mask, frames, the last frame, counters, hashes, budget, stage, timings.
pub fn status(row: &mut Row<'_>) {
    row.int("armed", STATE.switches.armed.load(Ordering::Relaxed));
    row.uint("mask", STATE.switches.mask.get());
    row.u64("frames", STATE.stamping.frames.get());
    row.uint("count", STATE.stamping.last_count.get());
    row.uint("bank", STATE.stamping.last_bank.get());
    row.hex64("time", STATE.stamping.last_time.get());
    row.u64("stamped", STATE.stamping.stamped.get());
    row.u64("current", STATE.stamping.current.get());
    row.u64("stale", STATE.stamping.stale.get());
    row.u64("skipped", STATE.stamping.skipped.get());
    row.u64("unmapped", STATE.keys.unmapped.get());
    row.hex64("order", STATE.stamping.order_hash.get());
    row.hex64("stamps", STATE.stamping.stamp_hash.get());
    row.u64("budget_frames", STATE.budget.frames.get());
    row.int("budget_applied", STATE.budget.applied.raw());
    row.int("budget_restored", STATE.budget.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::Relaxed));
    row.u64("collect_us", STATE.timings.collect_us.get());
    row.u64("sort_us", STATE.timings.sort_us.get());
    row.u64("refresh_us", STATE.timings.refresh_us.get());
    row.u64("total_us", STATE.timings.total_us.get());
    row.u64("max_total_us", STATE.timings.max_total_us.get());
    row.u64("reuses", STATE.order.reuses.get());
    row.u64("rebuilds", STATE.order.rebuilds.get());
    row.u64("lookups", STATE.keys.lookups.get());
    row.u64("id_hits", STATE.keys.hits.get());
    row.u64("created", STATE.keys.created.get());
    row.hex64("walk", STATE.walk.hash.get());
    row.int("restamp", STATE.switches.restamp.load(Ordering::Relaxed));
    row.u64("restamped", STATE.stamping.restamped.get());
    row.key("early");
    row.append_uint(STATE.early.every.get());
    row.append_text(":");
    row.append_uint(STATE.early.count.get());
    row.u64("early_calls", STATE.early.calls.get());
    row.u64("early_refreshed", STATE.early.refreshed.get());
    if row.fits() {
        players(row);
        riders(row);
        crate::determinism::creation::world_identity::report(row);
    }
}
