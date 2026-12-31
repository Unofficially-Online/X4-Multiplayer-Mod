//! The pilot death row's collect= and collect_diag= parts (pkup_status), written as C's snprintf calls wrote them.
use x4::{AtomicI64, Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{DIAG_VALUES, KINDS};

/// A counter's value.
fn count(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::SeqCst)
}

/// " collect=..." up to collect_why: one snprintf in C.
fn head(row: &mut Row) {
    let c = &STATE.counts;
    let scoped: i64 = c.scoped.iter().map(count).sum();
    row.append_text(" collect=").append_int(c_api::installed()).append_text("/").append_int(KINDS as i32);
    row.append_text("/").append_i64(scoped).append_text("/").append_i64(count(&c.refused)).append_text("/");
    row.append_i64(count(&c.played)).append_text(":").append_i64(count(&c.dropped));
    row.append_text(" nav:probe:sat:tower:wares:learn=");
    for (i, kind) in c.scoped.iter().enumerate() {
        if i > 0 {
            row.append_text(":");
        }
        row.append_i64(count(kind));
    }
    row.append_text(" collect_why=").append_ctext(c_api::why());
}

/// The row part: the head; when it fits, the two diagnosis rows while the text fits.
pub fn status(row: &mut Row) {
    head(row);
    if !row.fits() {
        return;
    }
    for (r, values) in STATE.counts.diag.iter().enumerate() {
        if !row.fits() {
            break;
        }
        row.append_text(if r > 0 { " slot:" } else { " collect_diag=p1:" });
        for (i, value) in values.iter().enumerate().take(DIAG_VALUES) {
            if !row.fits() {
                break;
            }
            if i > 0 {
                row.append_text("/");
            }
            row.append_i64(count(value));
        }
    }
}
