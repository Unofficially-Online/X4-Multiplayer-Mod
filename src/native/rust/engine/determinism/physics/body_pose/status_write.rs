//! The BODY_POSE_ROW text and the BODY_POSE status row (C's bpose_row_text and bpose_status).
use x4::{Ordering, Row};

use super::dodge;
use super::state::STATE;
use super::types::{MATRIX, Matrix, Mode, PortableRef, RING, SITE_CALLS, SITES, row_kind};

/// Bytes of a reference's text and its NUL (C's `char a[40]`).
const REF_TEXT: usize = 40;
/// Bytes of a matrix as X4 keeps it.
const MATRIX_BYTES: usize = 4 * MATRIX;

/// Lower-case hex digits.
const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// The rows written so far (read before the row's text begins, as C reads it).
pub fn rows_count() -> i64 {
    STATE.counts.rows.load(Ordering::SeqCst)
}

/// A matrix's bytes as lower-case hex, two digits a byte (C's row_hex_bytes of 64 bytes).
fn matrix_hex(matrix: &Matrix) -> [u8; 2 * MATRIX_BYTES] {
    let mut text = [0u8; 2 * MATRIX_BYTES];
    for (i, value) in matrix.iter().enumerate() {
        for (k, byte) in value.to_le_bytes().iter().enumerate() {
            let at = 2 * (4 * i + k);
            text[at] = DIGITS[usize::from(byte >> 4)];
            text[at + 1] = DIGITS[usize::from(byte & 15)];
        }
    }
    text
}

/// `key=<ref>`, the reference as "%016llx/%u/%u" (C's ptf_ref_text).
fn ref_field(row: &mut Row<'_>, key: &str, r: PortableRef) {
    let mut text = [0u8; REF_TEXT];
    let mut part = Row::begin(&mut text);
    part.append_hex64(r.key).append_text("/").append_uint(r.klass).append_text("/").append_uint(r.depth);
    let n = part.len();
    row.chars(key, &text[..n]);
}

/// The BODY_POSE_ROW of one index into `row` (begun by the caller before this, as C's status_begin): 0 when there
/// is no ring, no such row yet or it is being written; an evicted row says evicted=1.
pub fn row_text_write(index: u64, count: i64, row: &mut Row<'_>) -> i32 {
    let Some(ring) = STATE.ring.get() else {
        return 0;
    };
    if index as i64 >= count {
        return 0;
    }
    if count > RING as i64 && index < (count - RING as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
        return row.end();
    }
    let r = &ring.rows()[(index % RING as u64) as usize];
    if r.ready.load(Ordering::SeqCst) != index as i64 + 1 {
        return 0;
    }
    let kind = r.kind.get();
    let time = r.time.get().to_bits();
    let (a, b) = (r.a.get(), r.b.get());
    let sim = matrix_hex(&r.sim.get());
    let native = matrix_hex(&r.native.get());
    row.u64("index", index);
    row.u64("tick", r.tick.get());
    row.text("kind", row_kind::NAMES.get(kind as usize).unwrap_or(&row_kind::NAMES[0]));
    ref_field(row, "a", a);
    ref_field(row, "b", b);
    row.hex_digits("ctrl", r.ctrl_vt.get(), 8);
    row.hex64("time", time);
    let site = r.site.get() as usize;
    if let Some(name) = dodge::row_site(site) {
        row.text("sim", "-").text("native", "-").text("site", name);
        return row.end();
    }
    if kind == row_kind::OTHER {
        row.text("sim", "-");
    } else {
        row.chars("sim", &sim);
    }
    row.chars("native", &native);
    row.text("site", SITE_CALLS[if site < SITES { site } else { 0 }].name);
    row.end()
}

/// `name:diverted/differs` of site `i`, after a comma for every site but the first.
fn site_part(row: &mut Row<'_>, i: usize) {
    if i != 0 {
        row.append_text(",");
    }
    row.append_text(SITE_CALLS[i].name);
    row.append_text(":");
    row.append_i64(STATE.counts.site_diverted[i].load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(STATE.counts.site_differs[i].load(Ordering::SeqCst));
}

/// The BODY_POSE status row (C's bpose_status): its length, 0 when it does not fit.
pub fn status_write(row: &mut Row<'_>) -> i32 {
    let counts = &STATE.counts;
    let time = STATE.last_time.get().to_bits();
    let mode = STATE.mode.get();
    row.text(
        "mode",
        if mode == Mode::SIM {
            "sim"
        } else if mode == Mode::OBSERVE {
            "observe"
        } else {
            "off"
        },
    );
    row.int("installed", STATE.installed.raw());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("calls", counts.calls.load(Ordering::SeqCst));
    row.i64("outside", counts.outside.load(Ordering::SeqCst));
    row.i64("trivial", counts.trivial.load(Ordering::SeqCst));
    row.i64("other", counts.other.load(Ordering::SeqCst));
    row.i64("diverted", counts.diverted.load(Ordering::SeqCst));
    row.i64("differs", counts.differs.load(Ordering::SeqCst));
    row.i64("rows", counts.rows.load(Ordering::SeqCst));
    row.i64("dropped", counts.dropped.load(Ordering::SeqCst));
    row.i64("failures", counts.failures.load(Ordering::SeqCst));
    row.hex64("time", time);
    row.key("sites");
    for i in 0..SITES {
        site_part(row, i);
    }
    row.int("active", STATE.active_done.raw());
    row.i64("active_differs", counts.active_differs.load(Ordering::SeqCst));
    let (forced, changed) = super::c_api::undocks();
    row.key("undock");
    row.append_i64(forced);
    row.append_text("/");
    row.append_i64(changed);
    row.int("refs", STATE.refs_done.raw());
    dodge::status_write(row);
    row.end()
}
