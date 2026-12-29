//! Adaptive: protocol 5, the relay chooses the input lag L (window k = L-1) from measured round trips and may change
//! it in play. A proposal sealed at tick c applies at c + L(c); the schedule rides in every permit and each client
//! checks every permit against its own copy (stops 190-194). With forwarding a client may run up to m ticks past the
//! newest confirmed tick on the relay's forwarded copies, which the permits confirm later (114, 115). It answers the
//! relay's pings with the hold time. LOCKSTEP-CRITICAL: it decides which inputs a tick runs with.
//! With peer-to-peer paths each proposal also goes direct to the other players (paths_punch.rs, directs_read.rs).
//! Turn on: native_gate_lookahead = 'adaptive', native_gate_adaptive_forward, native_gate_p2p.
//! History: docs/native/history/adaptive.md
mod c_api;
mod copies_decode;
mod copies_resolve;
mod datagrams_read;
mod directs_read;
mod entries_set;
mod entries_verify;
mod haves_answer;
mod heads_encode;
mod hellos_write;
mod lua_export;
mod parts_join;
mod paths_punch;
mod permits_apply;
mod permits_decode;
mod ports_renew;
mod protocol_arm;
mod reports_write;
mod schedule_resolve;
mod state;
mod status_write;
mod types;

use x4::CText;

pub(crate) use c_api::wire_send;
use c_api::{
    completed_tick, mark_send_time, report_copies, seal_report, send_new_report, set_report_copies,
    set_source_set,
};
use state::STATE;
use types::{CARRY_FIRST, Copies, Entry, FWD_TOP_FIRST, Permit, Run, STOP_OWN_PROPOSAL};

/// This session replays a recorded journal (test only: X4LAN_REPLAY_INPUTS=1); false in every played game.
pub(crate) fn replays() -> bool {
    c_api::replay_on()
}

/// Empties the schedule, the permits and the forwarding rings at the gate start (C's adapt_reset, UI thread). The
/// arming (protocol 5, kmax, forwarding, replay) and the parse scratch stay; the socket counts as empty from now.
pub fn reset() {
    STATE.entries.fill(Entry::EMPTY);
    STATE.permits.fill(Permit::EMPTY);
    STATE.epoch.set(0);
    STATE.dropped_mask.set(0);
    STATE.follows.set(0);
    STATE.cursor.set(0);
    c_api::set_source(0);
    set_source_set(0);
    STATE.pings.set(0);
    STATE.ports_opened.set(0);
    STATE.ports_kept.set(0);
    STATE.gaps.set(0);
    c_api::set_ready_count(0);
    STATE.idle.set(0);
    STATE.resends.set(0);
    STATE.stale.set(0);
    STATE.duplicates.set(0);
    STATE.ahead_max_ticks.set(0);
    STATE.why.set(CText::of(c"none"));
    STATE.recv_err.set(-1);
    STATE.recv_err_streak.set(0);
    STATE.empty_qpc.set(x4::os::performance_counter());
    STATE.copies.fill(Copies::EMPTY);
    STATE.runs.fill(Run::EMPTY);
    STATE.confirmed.fill(0);
    STATE.final_tick.set(0);
    STATE.forward_top.set(FWD_TOP_FIRST);
    STATE.copy_runs.set(0);
    STATE.copies_checked.set(0);
    STATE.copies_received.set(0);
    STATE.copy_duplicates.set(0);
    STATE.copies_stale.set(0);
    STATE.hellos.set(0);
    STATE.parts_hellos.set(0);
    STATE.parts_received.set(0);
    STATE.parts_joined.set(0);
    STATE.lost_asked.set(0);
    STATE.ring_waits.set(0);
    if report_copies() > CARRY_FIRST {
        set_report_copies(CARRY_FIRST); // the last session's line lost packets (NGCARRY)
    }
    parts_join::reset();
    paths_punch::reset();
}

/// One gated frame (C's adapt_frame): a proposal at a quiet tick stops (192); else seal and send the report of the
/// completed tick (`packet`: None = NULL), the hellos with tick 0's, then wait for the next permit. 0 or the stop.
pub fn frame(packet: Option<&[u8]>, reply: &mut [u8]) -> u32 {
    let quiet = permits_apply::quiet_check();
    if quiet != 0 {
        return quiet;
    }
    if !seal_report(completed_tick(), packet) {
        return STOP_OWN_PROPOSAL;
    }
    mark_send_time(completed_tick());
    send_new_report(completed_tick(), x4::net::tick_count_ms());
    paths_punch::send_copies(completed_tick(), x4::net::tick_count_ms()); // peer-to-peer paths: the same bytes direct
    if completed_tick() == 0 {
        hellos_write::send_hellos();
    }
    if STATE.parts_hellos.get() == 0 {
        hellos_write::send_parts_hello(); // with this client's first report, a joiner's too
    }
    datagrams_read::wait(reply)
}
