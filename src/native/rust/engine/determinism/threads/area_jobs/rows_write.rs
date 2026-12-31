//! The released jobs' rows (AREA_JOB_ROW): written by the main thread at a release, read one by one by the UI
//! thread (C's areaj_rows ring and areaj_row_next).
use x4::Ordering;
use x4::Row;
use x4::c::c_int;

use super::state::STATE;
use super::types::{JobRow, ROWS};

/// A released job's row into the ring; dropped when the ring is full (C's block in areaj_release).
pub fn row_add(row: JobRow) {
    let at = STATE.row_head.load(Ordering::Relaxed);
    if at - STATE.row_tail.load(Ordering::Relaxed) < ROWS as i64 {
        STATE.rows[(at % ROWS as i64) as usize].set(row);
        STATE.row_head.swap(at + 1, Ordering::SeqCst);
    }
}

/// The ring index of the next row to read; None when none waits (C's first lines of areaj_row_next).
pub fn row_waiting() -> Option<i64> {
    let tail = STATE.row_tail.load(Ordering::Relaxed);
    if tail >= STATE.row_head.load(Ordering::SeqCst) {
        return None;
    }
    Some(tail)
}

/// The waiting row at `tail` written, then taken off the ring; the row's length (C's areaj_row_next).
pub fn row_write(row: &mut Row<'_>, tail: i64) -> c_int {
    let r = STATE.rows[(tail % ROWS as i64) as usize].get();
    row.u64("tick", r.tick);
    row.uint("ordinal", r.ordinal);
    row.u64("release", r.release);
    row.u64("at", r.done_tick);
    row.uint("us", r.us);
    row.uint("wait_us", r.wait_us);
    row.uint("posted", u32::from(r.posted));
    row.uint("failed", u32::from(r.failed));
    row.hex64("hash", r.hash);
    if r.is_probe {
        row.text("of", "probe");
    }
    row.key("q");
    let bytes = if r.is_probe { size_of::<f32>() } else { r.result.len() };
    for &byte in &r.result[..bytes] {
        if !row.has_room(2) {
            break;
        }
        row.append_hex_digits(u32::from(byte), 2);
    }
    STATE.row_tail.swap(tail + 1, Ordering::SeqCst);
    row.end()
}

/// The next AREA_JOB_ROW into a Rust buffer; 0 when none waits (C's areaj_row_next over the Lua buffer).
pub fn row_next(out: &mut [u8]) -> c_int {
    let Some(tail) = row_waiting() else {
        return 0;
    };
    let mut row = Row::begin(out);
    row_write(&mut row, tail)
}
