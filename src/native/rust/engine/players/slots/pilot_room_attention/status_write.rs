//! The pilot slots row's rat= and rat_why= part (prat_status), after n bytes of it.
use x4::{Ordering, Row};

use super::c_api;
use super::state::STATE;

/// rat_why's text as C's why[32] holds it: "pins:<rva hex>" after a pin failure, else prat_why (C's strcmp of a
/// NULL prat_why faults: so does this).
fn why_text(buffer: &mut [u8; 32]) {
    let why = c_api::why();
    assert!(!why.is_null(), "prat_why NULL (C's strcmp faults)");
    let mut row = Row::begin(buffer);
    if why.is(c"pins") {
        row.append_text("pins:").append_hex(c_api::failed_rva());
    } else {
        row.append_ctext(why);
    }
    row.finish();
}

/// " rat=<installed>:<asked>/<raised>/<recomputed> rat_why=<why>" (one snprintf in C).
pub fn part(row: &mut Row) {
    let mut why = [0u8; 32];
    why_text(&mut why);
    row.append_text(" rat=").append_int(c_api::installed_c()).append_text(":");
    row.append_i64(STATE.asked.load(Ordering::SeqCst)).append_text("/");
    row.append_i64(STATE.raised.load(Ordering::SeqCst)).append_text("/");
    row.append_i64(STATE.recomputed.load(Ordering::SeqCst)).append_text(" rat_why=").append_chars(&why);
    row.append_text(" rat1=").append_int(c_api::first()).append_text(":");
    row.append_i64(STATE.raised_first.load(Ordering::SeqCst));
    row.append_text(" ratbay=").append_i64(STATE.raised_bays.load(Ordering::SeqCst));
}

/// Counters followed by the latest player, parent, computer, AI context and wake readings in slot order.
pub fn players(row: &mut Row) {
    row.append_text(" pat=").append_int(STATE.player_on.get()).append_text(":");
    row.append_i64(STATE.checks.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.runs.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.children.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.still.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.refused.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.notlive.load(Ordering::SeqCst));
    row.append_text("/").append_i64(STATE.faults.load(Ordering::SeqCst));
    for k in 1..=c_api::PLAYER_SLOTS {
        if STATE.seen_mask.get() & (1 << k) == 0 {
            continue;
        }
        let [player, parent, child, selected, wake] = STATE.seen.at(k);
        row.append_text(" pat").append_uint(k as u32).append_text("=").append_int(player);
        row.append_text("/").append_int(parent).append_text("/").append_int(child);
        row.append_text("/").append_int(selected).append_text("/").append_hex(wake as u32);
    }
}
