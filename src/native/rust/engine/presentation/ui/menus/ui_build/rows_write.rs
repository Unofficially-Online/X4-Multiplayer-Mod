//! The rows (C's control.h): the UIBUILD_1 receipt of a tick, the refusals since the last call, the
//! UI_BUILD_STATUS row.
use core::ffi::c_int;
use core::sync::atomic::Ordering::SeqCst;

use x4::Row;

use super::c_api;
use super::plot_size;
use super::state::STATE;
use super::types::{CLAIMS, FAMILIES, RING};

/// The receipt "UIBUILD_1:tick:batches:hash", with ":C<the construction ID counter>" while it is kept: its length,
/// 0 when it does not fit.
pub fn frame_text(row: &mut Row<'_>, tick: u64) -> c_int {
    let current = STATE.frame_tick.get() == tick;
    row.append_text("UIBUILD_1:").append_u64(tick).append_text(":");
    row.append_uint(if current { STATE.frame_batches.get() } else { 0 }).append_text(":");
    row.append_hex64(if current { STATE.frame_hash.get() } else { 0 });
    if row.end() != 0 && STATE.cid_on.get() != 0 {
        row.append_text(":C").append_hex_u64(c_api::cid_counter());
    }
    row.end()
}

/// The refusals since the last call into `out`, "tick:what:why,...", as many whole entries as fit: the length.
pub fn refusals_text(out: &mut [u8]) -> c_int {
    let mut n = 0usize;
    out[0] = 0;
    while STATE.ring_tail.get() != STATE.ring_head.get() {
        let refusal = STATE.ring.at(STATE.ring_tail.get() as usize % RING);
        let room = out.len() - n;
        let mut row = Row::begin(&mut out[n..]);
        row.append_text(if n != 0 { "," } else { "" });
        row.append_u64(refusal.tick).append_text(":").append_ctext(refusal.what).append_text(":");
        row.append_ctext(refusal.why);
        let more = row.length();
        if more < 0 || more as usize >= room {
            break;
        }
        n += more as usize;
        STATE.ring_tail.set(STATE.ring_tail.get().wrapping_add(1));
    }
    n as c_int
}

/// The UI_BUILD_STATUS row: its length.
pub fn status(row: &mut Row<'_>) -> c_int {
    row.text("ui_build", if STATE.armed.get() != 0 { "armed" } else { "off" });
    row.hex("families", c_api::families() & FAMILIES);
    row.int("factions", STATE.factions.get());
    row.uint("claims", CLAIMS as u32);
    row.i64("captured", STATE.captured.load(SeqCst));
    row.i64("checks", STATE.checks.load(SeqCst));
    row.i64("refused", STATE.refused.load(SeqCst));
    row.key("out");
    row.append_i64(STATE.batches_out.load(SeqCst)).append_text("/").append_i64(STATE.parts_out.load(SeqCst));
    row.i64("dropped", STATE.dropped.load(SeqCst));
    row.uint("open", STATE.open_records.get());
    row.key("in");
    row.append_i64(STATE.batches_in.load(SeqCst)).append_text("/").append_i64(STATE.parts_in.load(SeqCst));
    row.i64("torn", STATE.torn.load(SeqCst));
    row.i64("ran", STATE.records_ran.load(SeqCst));
    row.i64("skipped", STATE.records_skipped.load(SeqCst));
    row.i64("lua", STATE.lua_records.load(SeqCst));
    row.key("plan");
    row.append_i64(STATE.plan_captured.load(SeqCst)).append_text("/");
    row.append_i64(STATE.plan_refused.load(SeqCst)).append_text("/");
    row.append_i64(STATE.plan_ran.load(SeqCst)).append_text("/");
    row.append_i64(STATE.plan_valid.load(SeqCst)).append_text("/");
    row.append_i64(STATE.plan_skipped.load(SeqCst));
    row.ctext("why", STATE.plan_last_why.get());
    row.key("cid");
    row.append_text(if STATE.cid_on.get() != 0 { "kept" } else { "off" }).append_text("/");
    row.append_i64(STATE.plan_ids_rewinds.load(SeqCst)).append_text("/");
    row.append_i64(STATE.plan_ids_rewound.load(SeqCst));
    plot_size::fields(row);
    row.end()
}
