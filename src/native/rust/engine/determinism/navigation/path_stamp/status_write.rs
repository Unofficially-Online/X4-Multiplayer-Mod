//! The PATH_STAMP status row (C: pstamp_status).
use x4::{Ordering, Row};

use super::state::STATE;
use super::types::MODE_CHECK;

/// The mode's word in the row.
fn mode_text() -> &'static str {
    let mode = STATE.switches.mode.load(Ordering::Relaxed);
    if mode == MODE_CHECK {
        "check"
    } else if mode != 0 {
        "on"
    } else {
        "off"
    }
}

/// pstamp_status: mode, counters, times, the check's differences, stage, failures.
pub fn status(row: &mut Row<'_>) {
    let counts = &STATE.counts;
    let timings = &STATE.timings;
    row.text("mode", mode_text());
    row.u64("steps", counts.steps.get());
    row.u64("lists", counts.lists.get());
    row.u64("inline", counts.inline.get());
    row.u64("held", counts.held.get());
    row.u64("remade", counts.remade.get());
    row.u64("plain", counts.plain_sum.get());
    row.u64("late", counts.late_sum.get());
    row.uint("late_max", counts.late_max.get());
    row.u64("unexpected", counts.unexpected.get());
    row.u64("list_us", timings.list_us.get());
    row.u64("plain_us", timings.plain_us.get());
    row.u64("late_us", timings.late_us.get());
    row.u64("sum_list_us", timings.sum_list_us.get());
    row.u64("sum_plain_us", timings.sum_plain_us.get());
    row.u64("sum_late_us", timings.sum_late_us.get());
    row.u64("checks", counts.checks.get());
    row.u64("check_list", counts.check_list.get());
    row.u64("check_kind", counts.check_kind.get());
    row.u64("check_store", counts.check_store.get());
    row.ctext("stage", STATE.switches.stage.get());
    let failures = counts
        .check_list
        .get()
        .wrapping_add(counts.check_kind.get())
        .wrapping_add(counts.check_store.get())
        .wrapping_add(counts.unexpected.get());
    row.u64("failures", failures);
    if STATE.direct.get() != 0 {
        let mark = row.mark();
        row.uint("stamp_direct", STATE.direct.get());
        row.u64("stamp_calls", STATE.candidates.get());
        row.u64("stamp_mismatch", STATE.mismatches.get());
        row.keep_whole_or_clear(mark, 0);
    }
    crate::perf::pipe_path::inputs_probe::status(row);
    crate::perf::v3_scripts::compared(row);
    crate::determinism::scripts::ai_timers::fields(row);
    crate::perf::bank_writer::chain::fields(row);
}
