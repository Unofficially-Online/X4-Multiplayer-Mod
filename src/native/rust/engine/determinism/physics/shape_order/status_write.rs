//! SHAPE_ORDER_ROW (one row per moved child) and the SHAPE_ORDER status row (C: sorder_mode_name,
//! sorder_row_text, sorder_status).
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{KEY_INDEX_MASK, PLACE, RING, SYNC, WAIT};

/// The armed mode's name (C's sorder_mode_name).
fn mode_name() -> &'static str {
    match STATE.mode.get() {
        SYNC => "sync",
        WAIT => "wait",
        PLACE => "place",
        _ => "off",
    }
}

/// Row `index` of the moved children into `row` (begun by the caller, as C begins before its checks): its end,
/// "evicted" when the ring has passed it, 0 when not written yet (C's sorder_row_text).
pub fn write_move_row(index: u64, row: &mut Row<'_>) -> c_int {
    let count = STATE.rows.load(Ordering::SeqCst);
    if index as i64 >= count {
        return 0;
    }
    if count > RING as i64 && index < (count - RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return row.end();
    }
    let r = STATE.ring.at((index % RING as u64) as usize);
    row.u64("index", index);
    row.u64("tick", r.tick);
    row.uint("from", r.from);
    row.uint("to", r.to);
    row.uint("children", r.count);
    row.end()
}

/// The SHAPE_ORDER status row (C's sorder_status).
pub fn write_status(row: &mut Row<'_>) {
    let c = &STATE.counts;
    let tick = c.tick.get();
    row.text("mode", mode_name());
    row.int("installed", STATE.installed.raw());
    row.u64("frame", c_api::stats_issued());
    row.u64("last_tick", if tick == u64::MAX { 0 } else { tick });
    row.u64("moves", c.frame_moves.get());
    row.u64("total_moves", c.moves.get());
    row.u64("removals", c.removals.get());
    row.u64("appends", c.appends.get());
    row.u64("native", c.native.get());
    row.i64("rows", STATE.rows.load(Ordering::SeqCst));
    row.u64("waits", c.waits.get());
    row.u64("wait_passes", c.wait_passes.get());
    row.u64("wait_us", c.wait_us.get());
    row.u64("max_wait_us", c.wait_max_us.get());
    row.u64("last_pending", c.last_pending.get());
    row.u64("requests", c.requests.get());
    row.u64("cached", c.cached_hits.get());
    row.u64("loads", c.loads.get());
    row.u64("load_us", c.load_us.get());
    row.u64("max_load_us", c.load_max_us.get());
    row.u64("passed", c.passed.get());
    row.u64("alt_keys", c.alt_keys.get());
    write_tail(row);
}

/// The status row from `resident` on.
fn write_tail(row: &mut Row<'_>) {
    let c = &STATE.counts;
    let files = &STATE.files;
    row.u64("resident", c.resident.get());
    row.u64("invalid", c.invalid.get());
    row.u64("unloaded", c.unloaded.get());
    row.u64("mass_forced", c.mass_forced.get());
    row.u64("boot_moves", c.boot_moves.get());
    row.u64("boot_forced", c.boot_forced.get());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.u64("boot_loads", c.boot_loads.get());
    row.u64("boot_native", c.boot_native.get());
    row.u64("scene_syncs", STATE.scenes.syncs.get());
    row.int("keep", files.keep_on.raw());
    row.u64("files", files.files.get());
    row.u64("first_loads", files.first_loads.get());
    row.u64("repeat_loads", files.repeat_loads.get());
    row.u64("held", files.held.get());
    row.u64("held_full", files.held_full.get());
    row.u64("direct", c.direct.get());
    row.u64("given_up", c.given_up.get());
    write_file(row, "given_up_file", c.given_up_file.get());
    row.u64("late", c.late.get());
    write_file(row, "late_file", c.late_file.get());
}

/// ` name=type:index`, a file's key as the hang text writes it; '-' for none (C's sorder_file_text).
fn write_file(row: &mut Row<'_>, name: &str, key: u64) {
    row.key(name);
    if key == 0 {
        row.append_text("-");
        return;
    }
    row.append_uint(((key >> 32) & 0xff) as u32).append_text(":");
    row.append_hex_digits((key as u32) & KEY_INDEX_MASK, 6);
}
