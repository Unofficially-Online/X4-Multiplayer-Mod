//! The PATH_PARALLEL status row (C: ppar_keyed_status, ppar_status): the last pass's agents, groups, members
//! and timings, their sums and maximum, the helpers, the members' order hash, inline=, lean, hints, the keyed
//! part (keyed=, turns=, alt=), failures.
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{KEYED_MAX, ORDER_NAMES};

/// The keyed part's buffer in the row (C's `char keyed[512]`).
const KEYED_ROOM: usize = 512;

/// The keyed part, " keyed=P:period:full:spliced turns=full/us,.. alt=P:passes:full:us:max,..", continuing a
/// row in `out` (nothing while off); its length, 0 when off or cut.
pub fn keyed_status(out: &mut [u8]) -> c_int {
    if let Some(first) = out.first_mut() {
        *first = 0;
    }
    let keyed = STATE.keyed.get();
    let alts = STATE.alts.get();
    if keyed == 0 && alts == 0 {
        return 0;
    }
    let t = &STATE.timings;
    let now = STATE.now.get();
    let mut row = Row::continue_at(out);
    row.key("keyed").append_uint(keyed).append_text(":").append_uint(now).append_text(":");
    row.append_uint(t.last_full.get()).append_text(":").append_uint(t.spliced.get());
    row.key("turns");
    for i in 0..(now as usize).min(KEYED_MAX) {
        if i != 0 {
            row.append_text(",");
        }
        row.append_uint(t.turn_full.at(i)).append_text("/").append_u64(t.turn_us.at(i));
    }
    row.key("alt");
    for i in 0..(if alts != 0 { alts } else { 1 }) as usize {
        let passes = t.alt_passes.at(i);
        let p = if passes != 0 { passes } else { 1 };
        if i != 0 {
            row.append_text(",");
        }
        row.append_uint(if alts != 0 { STATE.alt.at(i) } else { keyed }).append_text(":");
        row.append_u64(passes).append_text(":").append_u64(t.alt_full.at(i) / p).append_text(":");
        row.append_u64(t.alt_us.at(i) / p).append_text(":").append_u64(t.alt_max.at(i));
    }
    row.end()
}

/// The bytes of a C string in `text` (up to its 0).
fn until_zero(text: &[u8]) -> &[u8] {
    &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())]
}

/// The row into `row` (begun and ended by the caller).
pub fn write_status(row: &mut Row<'_>) {
    let mut keyed = [0u8; KEYED_ROOM];
    keyed_status(&mut keyed);
    let mut dock = [0u8; 256];
    if c_api::dock_status(dock.as_mut_ptr().cast(), dock.len()) <= 0 {
        dock[0] = 0;
    }
    let t = &STATE.timings;
    let c = &STATE.counters;
    let order = STATE.order.get();
    row.int("armed", STATE.active.load(Ordering::Relaxed));
    row.int("installed", STATE.installed.raw());
    row.int("wait", STATE.wait_installed.raw());
    row.uint("helpers", STATE.helpers.get());
    row.text("order", ORDER_NAMES[if (0..3).contains(&order) { order as usize } else { 0 }]);
    row.u64("tick", t.last_tick.get());
    row.u64("passes", t.passes.get());
    row.u64("batches", t.batches.get());
    row.uint("agents", STATE.ntasks.get());
    row.uint("groups", t.last_groups.get());
    row.uint("largest", t.last_largest.get());
    row.u64("members", t.last_members.get());
    row.u64("unmapped", t.last_unmapped.get());
    row.u64("pass_us", t.last_pass_us.get());
    row.u64("job_us", t.last_job_us.get());
    row.u64("walk_us", t.last_walk_us.get());
    row.u64("splice_us", t.last_splice_us.get());
    row.u64("wait_us", t.last_wait_us.get());
    row.u64("max_pass_us", t.max_pass_us.get());
    row.uint("queued", t.last_helpers.get());
    row.u64("joined", t.last_joined.get());
    row.u64("sum_pass_us", t.sum_pass_us.get());
    row.u64("sum_job_us", t.sum_job_us.get());
    row.u64("sum_walk_us", t.sum_walk_us.get());
    row.u64("sum_splice_us", t.sum_splice_us.get());
    row.u64("sum_wait_us", t.sum_wait_us.get());
    row.i64("own_groups", c.own_groups.load(Ordering::Relaxed));
    row.i64("helper_groups", c.helper_groups.load(Ordering::Relaxed));
    row.i64("helper_starts", c.helper_starts.load(Ordering::Relaxed));
    row.i64("helper_late", c.helper_late.load(Ordering::Relaxed));
    row.i64("queue_refused", c.queue_refused.load(Ordering::Relaxed));
    row.uint("no_token", t.no_token.get());
    row.hex64("order_hash", t.last_hash.get());
    row.u64("inline", t.inline_passes.get());
    row.u64("lists_us", t.last_lists_us.get());
    row.u64("keys_us", t.last_keys_us.get());
    row.u64("groups_us", t.last_groups_us.get());
    row.u64("sum_lists_us", t.sum_lists_us.get());
    row.u64("sum_keys_us", t.sum_keys_us.get());
    row.u64("sum_groups_us", t.sum_groups_us.get());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.int("lean", c_api::lean_mode());
    row.i64("hints", c.hints.load(Ordering::Relaxed));
    row.key("hint_bad").append_i64(c_api::lean_hint_bad());
    row.append_chars(until_zero(&keyed));
    row.append_chars(until_zero(&dock));
    let fast_hits = c.fast_cheap_hits.load(Ordering::Relaxed);
    let fast_fallbacks = c.fast_cheap_fallbacks.load(Ordering::Relaxed);
    if fast_hits != 0 || fast_fallbacks != 0 {
        row.i64("fast_cheap_hits", fast_hits);
        row.i64("fast_cheap_fallbacks", fast_fallbacks);
        row.i64("fc_form_hits", c.fast_cheap_form_hits.load(Ordering::Relaxed));
        row.key("fc_fb");
        for (idx, counter) in c.fast_cheap_fb.iter().enumerate() {
            if idx != 0 {
                row.append_text(":");
            }
            row.append_i64(counter.load(Ordering::Relaxed));
        }
    }
    super::leavers::fields(row);
    super::long_job::fields(row);
    super::sleep::fields(row);
    crate::perf::pipe_far::fields(row);
    crate::perf::pipe_path::status(row);
    crate::perf::v3_register::fields(row);
    crate::determinism::random::wake_spot::fields(row);
    crate::determinism::scripts::offer_order::fields(row);
    crate::determinism::creation::sign_order::fields(row);
    crate::determinism::scripts::person_size::fields(row);
    crate::determinism::physics::ray_ties::fields(row);
    crate::determinism::navigation::observe_speed::fields(row);
    crate::determinism::navigation::highway_players::tunnel_rider::fields(row);
    crate::determinism::navigation::copy_counts::fields(row);
    crate::determinism::navigation::course_stays::fields(row);
    crate::determinism::navigation::left_leader::fields(row);
    crate::determinism::attention::network_groups::fields(row);
    crate::determinism::flight::place_boxes::fields(row);
    crate::determinism::attention::network_mend::fields(row);
    crate::determinism::attention::none_saved::fields(row);
    crate::determinism::attention::plot_traffic::fields(row);
    crate::determinism::attention::traffic_tells::fields(row);
    crate::session::save_question::fields(row);
    row.i64("failures", c.failures.load(Ordering::Relaxed).wrapping_add(c_api::lean_hint_bad()));
}
