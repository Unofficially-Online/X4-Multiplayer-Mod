//! Event ordering totals and the individual entries retained in the census ring.
use x4::Row;

use super::c_api as state;
use super::types::ROWS;

/// The pass counters, order hash and cursor. Read the volatile cursor again for the overwrite count.
pub fn status(row: &mut Row<'_>) {
    row.int("armed", state::armed())
        .int("installed", state::installed.get())
        .u64("calls", state::calls.get())
        .u64("passes", state::passes.get())
        .u64("boot_passes", state::boot_passes.get())
        .u64("entries", state::total.get())
        .u64("runs", state::run_total.get())
        .u64("local", state::local.get())
        .u64("ties", state::ties.get())
        .u64("local_ties", state::local_ties.get())
        .u64("collisions", state::collisions.get())
        .u64("moved", state::moved.get())
        .u64("saturated", state::saturated.get())
        .key("last")
        .append_uint(state::last_count.get())
        .append_text("/")
        .append_uint(state::last_runs.get())
        .hex64("order", state::hash.get())
        .ctext("stage", state::stage())
        .int("restored", state::restored.get())
        .i64("failures", state::failures())
        .int("rows_armed", state::rows_armed())
        .uint("row_ticks", state::rows_ticks.get())
        .i64("rows", state::cursor());
    let overwritten =
        if state::cursor() > ROWS as i64 { state::cursor().wrapping_sub(ROWS as i64) } else { 0 };
    row.i64("row_overwritten", overwritten)
        .u64("row_faults", state::row_faults.get())
        .u64("created", state::created.get())
        .u64("view_runs", state::view_runs())
        .u64("view_entries", state::view_entries())
        .u64("split", state::split.get());
}

/// Decide whether an index is published before beginning the output buffer. Return its eviction status.
pub fn evicted(index: u64) -> Option<bool> {
    let cursor = state::published_cursor();
    if index as i64 >= cursor {
        return None;
    }
    Some(cursor > ROWS as i64 && index < (cursor - ROWS as i64) as u64)
}

/// Format an already published entry or the notice that its slot has been reused.
pub fn entry(row: &mut Row<'_>, index: u64, evicted: bool) {
    row.u64("index", index);
    if evicted {
        row.text("evicted", "1");
        return;
    }
    let record = state::ring().at(index as usize % ROWS);
    let kind = ["saved", "runtime", "none", "created"].get(record.klass as usize).copied().unwrap_or("?");
    row.uint("pass", record.pass)
        .uint("phase", u32::from(record.phase))
        .uint("tick", record.tick)
        .uint("slot", record.slot)
        .key("source")
        .append_text(kind)
        .append_text(":")
        .append_hex64(record.id)
        .hex("stype", record.source_type)
        .hex("etype", record.event_type)
        .hex64("due", record.due)
        .hex64("now", record.now);
}
