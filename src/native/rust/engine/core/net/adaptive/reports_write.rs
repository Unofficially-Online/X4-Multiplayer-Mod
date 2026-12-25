//! While waiting: the reports whose permits have not come are sent again (lookahead.h keeps and sends them). With
//! forwarding from the one the permit of F+1 waits for, however far back that is; without it the window's kmax.
//! While running on copies: the one report that brings a lost permit again.
use super::c_api::{report_holds, report_send, report_sent_ms};
use super::copies_resolve::{brought_by, oldest_needed};
use super::hellos_write::{send_hellos, send_parts_hello};
use super::schedule_resolve::entry;
use super::state::STATE;
use super::types::{RESEND_MS, RING};

/// The window k of the newest change: the longer lag of the last two entries, less one (0 before the plan).
pub fn newest_k() -> u64 {
    let epoch = STATE.epoch.get();
    if epoch == 0 {
        return 0;
    }
    let last = entry(epoch - 1).lag;
    let lag = if epoch > 1 && entry(epoch - 2).lag > last { entry(epoch - 2).lag } else { last };
    u64::from(lag.wrapping_sub(1))
}

/// Sends again every report of the span not sent for RESEND_MS (C's adapt_resend); report 0 takes the hellos
/// along, any report the one that says this client joins permits in parts.
pub fn resend_overdue(completed: u64, now_ms: u64) {
    let mut tick = completed.saturating_sub(u64::from(STATE.kmax.get()));
    if STATE.forward.get() != 0 && STATE.epoch.get() != 0 {
        tick = oldest_needed();
    }
    let mut sent = false;
    while tick <= completed {
        let slot = (tick % RING as u64) as usize;
        if report_holds(slot, tick) && now_ms.wrapping_sub(report_sent_ms(slot)) >= RESEND_MS {
            report_send(slot, now_ms);
            STATE.resends.bump();
            sent = true;
            if tick == 0 {
                send_hellos();
            }
        }
        tick = tick.wrapping_add(1);
    }
    if sent {
        send_parts_hello();
    }
}

/// Forwarding: a tick run on copies whose permit is missing while a later tick's came: that datagram was lost (or
/// overtaken). The one report that brings it again goes out at once, not first when this client has to wait (C's
/// adapt_ask_lost).
pub fn ask_lost(now_ms: u64) {
    let newest = (0..RING).map(|i| STATE.confirmed.at(i)).max().unwrap_or(0); // the newest confirmed tick, plus 1
    if newest <= STATE.final_tick.get().wrapping_add(1) {
        return;
    }
    let mut sent = false;
    for i in 0..RING {
        let missing = STATE.runs.with_mut(|runs| {
            let ran = &runs[i];
            (ran.used != 0 && ran.tick.wrapping_add(1) < newest).then(|| brought_by(ran))
        });
        let Some(source) = missing else {
            continue;
        };
        let slot = (source % RING as u64) as usize;
        if report_holds(slot, source) && now_ms.wrapping_sub(report_sent_ms(slot)) >= RESEND_MS {
            report_send(slot, now_ms);
            STATE.lost_asked.bump();
            sent = true;
        }
    }
    if sent {
        send_parts_hello();
    }
}
