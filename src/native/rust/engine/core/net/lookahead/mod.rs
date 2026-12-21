//! Lookahead: protocol 4, the input wire with a permit window of k ticks (1..8). Tick T's permit comes once every
//! client reported tick T-1-k and carries the proposals sealed then; a client runs at most k ticks ahead of the last
//! tick all reported and never guesses an input. LOCKSTEP-CRITICAL: it decides which inputs a tick runs with.
//! Peer links (peer.h), the relay's drops, the step rate (core/tick_rate.h) and the sync view ride on the permits.
//! Turn on: native_gate_lookahead = 1 (the session default). History: docs/native/history/lookahead.md
mod c_api;
mod datagrams_read;
mod decimal_decode;
mod heads_encode;
mod notices_decode;
mod permits_apply;
mod permits_decode;
mod reports_write;
mod state;
mod status_write;
mod types;

use c_api::{completed_tick, own_proposal, peer_reset, peer_sealed, sync_view_reset};
use state::STATE;
use types::{Permit, Report, STOP_OWN_PROPOSAL};

/// Empties the window at the gate start (C's lookahead_reset, UI thread): reports, permits, counters, the drop mask,
/// then peer links and the sync view. The copies counter and the redundancy setting stay.
pub fn reset() {
    STATE.reports.fill(Report::EMPTY);
    STATE.permits.fill(Permit::EMPTY);
    STATE.ready.set(0);
    STATE.ahead_max_ticks.set(0);
    STATE.idle.set(0);
    STATE.resends.set(0);
    STATE.stale.set(0);
    STATE.duplicates.set(0);
    STATE.dropped_mask.set(0);
    STATE.recv_err_streak.set(0);
    peer_reset();
    sync_view_reset();
}

/// One gated frame (C's lookahead_frame): seal and send the report of the completed tick (`packet`: None = NULL),
/// then wait for the next tick's permit, often already held. 0, or the stop reason.
pub fn frame(packet: Option<&[u8]>, reply: &mut [u8]) -> u32 {
    if !reports_write::seal(completed_tick(), packet, own_proposal()) {
        return STOP_OWN_PROPOSAL;
    }
    reports_write::send_new(completed_tick(), x4::net::tick_count_ms());
    let completed = completed_tick();
    let reason = peer_sealed(completed, reports_write::slot_of(completed));
    if reason != 0 { reason } else { datagrams_read::wait(reply) }
}
