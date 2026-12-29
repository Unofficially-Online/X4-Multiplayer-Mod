//! The status row: "adaptive kmax= epoch= k= lag= pilot= start= cursor= mask= ... why= replay=<on>/<differed>", the
//! newest entry's fields (k=-1 and zeros before the plan). The text is C's snprintf's, byte for byte.
use core::ffi::c_int;

use x4::Row;

use super::c_api::{replay_flag, report_copies, report_copies_sent};
use super::copies_resolve::window;
use super::schedule_resolve::entry;
use super::state::STATE;

/// Writes the row (C's adapt_status): its length, or 0 when it does not fit or could not be made.
pub fn write_status(row: &mut Row<'_>, capacity: usize) -> c_int {
    let epoch = STATE.epoch.get();
    let e = (epoch != 0).then(|| entry(epoch - 1));
    row.append_text("adaptive kmax=").append_uint(STATE.kmax.get());
    row.append_text(" epoch=").append_uint(epoch);
    row.append_text(" k=").append_int(e.map_or(-1, |e| (e.lag as c_int).wrapping_sub(1)));
    row.append_text(" lag=").append_uint(e.map_or(0, |e| e.lag));
    row.append_text(" pilot=").append_uint(e.map_or(0, |e| e.pilot));
    row.append_text(" start=").append_u64(e.map_or(0, |e| e.start));
    row.append_text(" cursor=").append_u64(STATE.cursor.get());
    row.append_text(" mask=").append_hex_digits(STATE.dropped_mask.get(), 2);
    row.append_text(" gaps=").append_u64(STATE.gaps.get());
    row.append_text(" pings=").append_u64(STATE.pings.get());
    row.append_text(" ready=").append_u64(super::c_api::ready_count());
    row.append_text(" ahead_max=").append_u64(STATE.ahead_max_ticks.get());
    row.append_text(" idle=").append_u64(STATE.idle.get());
    row.append_text(" resends=").append_u64(STATE.resends.get());
    row.append_text(" stale=").append_u64(STATE.stale.get());
    row.append_text(" duplicates=").append_u64(STATE.duplicates.get());
    let forward = if STATE.forward.get() != 0 { window() as c_int } else { -1 };
    row.append_text(" forward=").append_int(forward);
    row.append_text(" window=").append_uint(STATE.forward_top.get());
    row.append_text(" final=").append_u64(STATE.final_tick.get());
    row.append_text(" fwd_runs=").append_u64(STATE.copy_runs.get());
    row.append_text(" fwd_checked=").append_u64(STATE.copies_checked.get());
    row.append_text(" fwd_received=").append_u64(STATE.copies_received.get());
    row.append_text(" fwd_dupes=").append_u64(STATE.copy_duplicates.get());
    row.append_text(" fwd_stale=").append_u64(STATE.copies_stale.get());
    row.append_text(" why=").append_ctext(STATE.why.get());
    row.append_text(" replay=").append_int(replay_flag()).append_text("/").append_u64(STATE.replay_own.get());
    row.append_text(" parts=").append_u64(STATE.parts_received.get());
    row.append_text("/").append_u64(STATE.parts_joined.get()); // kept / permits joined from them
    row.append_text(" lost=").append_u64(STATE.lost_asked.get());
    row.append_text("/").append_u64(STATE.ring_waits.get()); // asked again while running / waits for the ring
    row.append_text(" carry=").append_uint(report_copies()); // older reports a new one takes along now / copies sent
    row.append_text("/").append_u64(report_copies_sent());
    if STATE.ports_opened.get() != 0 {
        row.append_text(" ports=").append_u64(STATE.ports_opened.get()); // opened on a deaf line / the new one was heard
        row.append_text("/").append_u64(STATE.ports_kept.get());
    }
    let recv_err = STATE.recv_err.get();
    if recv_err >= 0 {
        row.append_text(" recv_err=").append_int(recv_err);
    }
    super::paths_punch::write_status(row); // only with peer-to-peer paths armed
    let n = row.length();
    if n > 0 && (n as usize) < capacity { n } else { 0 }
}
