//! The status row: armed, the sites, each slot's kind, the counters, the open slot, the last credited research.
use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;
use super::types::{KIND_OWN, KIND_SHARED, LAST_SLOT, SITE_COUNT, WARE_ID_BYTES};

/// The row's fields in C's order (rsch_status).
pub fn status(row: &mut Row<'_>) {
    let mut kinds = [0u8; LAST_SLOT as usize];
    let mut n = 0;
    for k in 2..=LAST_SLOT {
        if !c_api::player(k).is_null() {
            kinds[n] = match STATE.kind.at(k as usize) {
                KIND_OWN => b'o',
                KIND_SHARED => b's',
                _ => b'?',
            };
            n += 1;
        }
    }
    row.text("research", if STATE.armed.is_set() { "armed" } else { "off" });
    row.ctext("why", STATE.why.get());
    row.int("sites", if STATE.installed.is_set() { 2 * SITE_COUNT as i32 } else { 0 });
    if n != 0 {
        row.chars("kinds", &kinds[..n]);
    } else {
        row.text("kinds", "-");
    }
    for (key, counter) in [
        ("exchanges", &STATE.exchanges),
        ("nested", &STATE.nested),
        ("finishes", &STATE.finishes),
        ("credited", &STATE.credited),
        ("told", &STATE.told),
        ("asked", &STATE.asked),
        ("unscoped", &STATE.unscoped),
        ("lost", &STATE.lost),
        ("offthread", &STATE.offthread),
    ] {
        row.i64(key, counter.load(Ordering::SeqCst));
    }
    row.key("private");
    row.append_text(if STATE.notices_ok.is_set() { "" } else { "off/" });
    row.append_i64(STATE.private.load(Ordering::SeqCst));
    if STATE.known.is_set() {
        row.text("known", "on");
    } else {
        row.ctext("known", STATE.known_why.get());
    }
    if STATE.diplomacy.is_set() {
        row.text("diplomacy", "on");
    } else {
        row.ctext("diplomacy", STATE.diplomacy_why.get());
    }
    row.uint("open", STATE.open.get());
    row.key("last");
    row.append_uint(STATE.last_slot.get());
    row.append_text(":");
    let ware = STATE.last_ware.get().map(|c| c as u8);
    let length = ware.iter().position(|&c| c == 0).unwrap_or(WARE_ID_BYTES);
    row.append_chars(&ware[..length]);
    super::cancel_trace::status(row);
}

/// The row into `out` as rsch_status answers it (status_end: its length, 0 when cut or empty).
pub fn status_into(out: &mut [u8]) -> usize {
    let mut row = Row::begin(out);
    status(&mut row);
    row.end() as usize
}
