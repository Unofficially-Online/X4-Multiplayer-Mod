//! A part of mpp_status's row; tools read its fields by position:
//! " notices=installed/asked/posted/moved/forwarded/unscoped/company/crossed/away attacked=on/moved/aside".
use x4::{Ordering, Row};

use super::state::STATE;

/// The part's fields in C's order (fnot_status).
pub fn status(row: &mut Row<'_>) {
    row.key("notices");
    row.append_int(STATE.installed.raw());
    for counter in [
        &STATE.asked,
        &STATE.posted,
        &STATE.moved,
        &STATE.forwarded,
        &STATE.unscoped,
        &STATE.company_answers,
        &STATE.crossed,
        &STATE.away,
    ] {
        row.append_text("/");
        row.append_i64(counter.load(Ordering::SeqCst));
    }
    row.key("attacked");
    row.append_int(STATE.attacked_on.raw());
    row.append_text("/");
    row.append_i64(STATE.attacked.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(STATE.aside.load(Ordering::SeqCst));
}
