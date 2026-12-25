//! The SPAWN_RNG status row and the SPAWN_RNG_ROW rows (C's spawn_rng_status and spawn_rng_row).
use x4::{Ordering, Row};

use super::state::STATE;
use super::types::{RING, UNKNOWN_DRAWS};

/// armed= installed= active= mode= restored= calls= boot_calls= keyed= null= unreadable= records= dropped= ring=
/// failures= resarea=.
pub fn status_write(row: &mut Row<'_>) {
    let cursor = STATE.cursor.load(Ordering::SeqCst);
    row.int("armed", STATE.armed.get());
    row.int("installed", STATE.installed.get());
    row.int("active", STATE.active.load(Ordering::SeqCst));
    row.int("mode", STATE.mode.get());
    row.int("restored", STATE.restored.get());
    row.i64("calls", STATE.calls.load(Ordering::SeqCst));
    row.i64("boot_calls", STATE.boot_calls.load(Ordering::SeqCst));
    row.i64("keyed", STATE.keyed.load(Ordering::SeqCst));
    row.i64("null", STATE.null.load(Ordering::SeqCst));
    row.i64("unreadable", STATE.unreadable.load(Ordering::SeqCst));
    row.i64("records", cursor);
    row.i64("dropped", if cursor > RING as i64 { cursor - RING as i64 } else { 0 });
    row.uint("ring", RING as u32);
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.key("resarea");
    row.append_u64(u64::from(STATE.resarea_installed.get() != 0));
    row.append_text("/");
    row.append_u64(STATE.resarea_calls.load(Ordering::SeqCst) as u64);
    row.key("mt");
    row.append_u64(u64::from(STATE.mt_installed.get() != 0));
    row.append_text("/");
    row.append_u64(STATE.mt_calls.load(Ordering::SeqCst) as u64);
}

/// The cursor when row `index` was written (C answers 0 without a row otherwise).
pub fn row_cursor(index: u64) -> Option<i64> {
    let cursor = STATE.cursor.load(Ordering::SeqCst);
    ((index as i64) < cursor).then_some(cursor)
}

/// Row `index` (absolute): evicted, or its fields with the job of its state; the row's answer.
pub fn row_write(index: u64, cursor: i64, row: &mut Row<'_>) -> i32 {
    if cursor > RING as i64 && index < (cursor - RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
    } else {
        let r = STATE.ring.at((index % RING as u64) as usize);
        row.u64("index", index);
        row.u64("tick", r.tick);
        row.uint("phase", r.phase);
        row.uint("ui", r.ui);
        row.uint("mode", r.mode);
        row.uint("normal", r.normal);
        row.hex64("state", r.state);
        row.hex64("key", r.key);
        row.hex64("caller", r.caller);
        row.hex64("entry", r.entry);
        row.hex64("exit", r.exit);
        row.i64("draws", if r.draws == UNKNOWN_DRAWS { -1 } else { i64::from(r.draws) });
        row.hex_u64("site", r.site);
        row.key("chain");
        row.append_hex(r.chain[0]);
        row.append_text(",");
        row.append_hex(r.chain[1]);
        row.append_text(",");
        row.append_hex(r.chain[2]);
        row.append_text(",");
        row.append_hex(r.chain[3]);
        row.hex64("job", STATE.job.get().map_or(0, |job| job(r.at)));
    }
    row.end()
}
