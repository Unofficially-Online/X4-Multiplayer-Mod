//! What the C unit sees of the lookahead window while C code still reads it (tools/dev/rust_shell.py), and one
//! import per gate global and neighbour call: the gate's stats and session, the wire, the wire crypto's transport,
//! peer links, the step rate, the sync view, the hot join, the pilot drops and the step watch.
use x4::CText;
use x4::c::*;

use crate::core::net::wire::BLOB_ROW_BYTES;

use super::datagrams_read::{drain, read_datagram, wait};
use super::decimal_decode::decode_decimal;
use super::notices_decode::is_stop;
use super::permits_apply::take;
use super::permits_decode::receive_permit;
use super::reports_write::{resend_overdue, seal, send, send_new};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{
    OwnProposal, PACKET_BYTES, Permit, REDUNDANT, RESEND_MS, RING, RateEntry, Report, STOP_AHEAD,
    STOP_CONFLICT, STOP_DROPPED,
};
use super::{frame, reset};

/// Stop: a peer copy differs (peer.h's PEER_STOP_MISMATCH; the Rust name differs, FAQ S30).
pub const STOP_PEER_MISMATCH: u32 = 104;
/// Stop: a step-rate entry refused (core/tick_rate.h's TRATE_STOP_REASON).
pub const STOP_RATE_REFUSED: u32 = 232;

/// A datagram C passes as (pointer, length): None for NULL; a length no permit has is passed empty (C refuses it
/// before reading a byte).
fn datagram<'a>(reply: *const c_char, length: usize) -> Option<&'a [u8]> {
    if reply.is_null() {
        return None;
    }
    Some(if length < crate::core::net::wire::PERMIT_MAX as usize {
        slice(reply.cast::<u8>(), length)
    } else {
        &[]
    })
}

/// A report datagram C passes to lookahead_seal: None for NULL; a length C refuses (0 or >= GATE_STATE_MAX) empty.
fn packet_of<'a>(packet: *const c_char, length: usize) -> Option<&'a [u8]> {
    if packet.is_null() {
        return None;
    }
    Some(if length < PACKET_BYTES { slice(packet.cast::<u8>(), length) } else { &[] })
}

/// The ring slot of a report pointer C passes (adaptive.h passes `&lookahead_reports[t % LOOKAHEAD_RING]`).
fn report_slot(report: *mut Report) -> usize {
    let base = STATE.reports.as_ptr().cast::<Report>().addr();
    let at = report.addr();
    let size = core::mem::size_of::<Report>();
    let slot = at.wrapping_sub(base) / size;
    assert!(
        at >= base && (at - base).is_multiple_of(size) && slot < RING,
        "lookahead_send: not a report of the ring"
    );
    slot
}

/// The caller's receive buffer of `capacity` bytes (lookahead_drain, lookahead_wait, lookahead_frame).
fn reply_buffer<'a>(reply: *mut c_char, capacity: usize) -> &'a mut [u8] {
    slice_mut(reply.cast::<u8>(), capacity)
}

/// lookahead_decimal for C (adaptive.h, peer.h): `out` is written only when digits were used (C faults on NULL then);
/// a NULL text with n > 0 ends the process as C's first read would.
fn decimal_c(text: *const c_char, n: usize, out: *mut u64) -> usize {
    assert!(!text.is_null() || n == 0, "lookahead_decimal: s");
    let mut value = 0;
    let digits = decode_decimal(slice(text.cast::<u8>(), n), &mut value);
    if digits != 0 {
        Word::from_c(out).expect("out").set(value);
    }
    digits
}

/// lookahead_datagram for C: `count` bytes and the 0 C writes after them.
fn datagram_c(reply: *mut c_char, count: c_int) -> c_uint {
    let count = usize::try_from(count).expect("count");
    read_datagram(slice_mut(reply.cast::<u8>(), count + 1), count)
}

/// lookahead_status for C: C's snprintf needs a buffer when the capacity is not 0.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "lookahead_status: out");
    let mut row = x4::Row::begin_c(out, capacity);
    write_status(&mut row, capacity)
}

/// Sends the datagram of the report in `slot` through the wire crypto (C's gate_wire_send(r->packet, r->length)).
pub fn send_report_packet(slot: usize) {
    let (packet, length) =
        STATE.reports.with_mut(|reports| (reports[slot].packet.as_ptr(), reports[slot].length));
    wire_send_c(packet, length);
}

/// gate_wire_recv into `reply` with C's `(int)capacity - 1` room: the bytes received, or negative.
pub fn wire_recv(reply: &mut [u8]) -> c_int {
    let room = (reply.len() as c_int).wrapping_sub(1);
    wire_recv_c(reply.as_mut_ptr().cast(), room)
}

/// ioctlsocket(connection, FIONREAD, &queued) on the relay's socket: 0 with the bytes waiting, or SOCKET_ERROR.
pub fn relay_bytes_queued(queued: &mut u32) -> i32 {
    x4::net::bytes_queued(relay_socket(), queued)
}

/// gate_blob_valid of a sealed proposal (None = NULL, checked with C's 481 as its size).
pub fn blob_valid(blob: Option<&[u8]>) -> bool {
    match blob {
        None => blob_valid_c(core::ptr::null(), BLOB_ROW_BYTES) != 0,
        Some(blob) => blob_valid_c(blob.as_ptr().cast(), blob.len()) != 0,
    }
}

/// The gate's own proposal for this frame (blob_proposal, read with strlen).
pub fn own_proposal() -> Option<&'static [u8]> {
    cstr(blob_proposal_c())
}

/// gate_permit_blobs over a permit: the canonical prefix (0-terminated), this client's own proposal, the parsed
/// blobs into the module's scratch rows.
pub fn permit_blobs(reply: &[u8], prefix: &[u8], slot: c_uint, clients: c_uint, own: OwnProposal) -> c_int {
    let own = match own {
        OwnProposal::Empty => c"".as_ptr(),
        OwnProposal::Any => proposal_any_c(),
        OwnProposal::Sealed(ring) => STATE.reports.with_mut(|reports| reports[ring].blob.as_ptr()),
    };
    let blobs = STATE.scratch.as_ptr().cast::<[c_char; 481]>();
    permit_blobs_c(reply.as_ptr().cast(), reply.len(), prefix.as_ptr().cast(), slot, clients, own, blobs)
}

/// peer_permit(tick, the parsed blobs): 1 without peer links, else their check's answer.
pub fn peer_permit(tick: u64) -> c_int {
    peer_permit_c(tick, STATE.scratch.as_ptr().cast::<[c_char; 481]>())
}

/// peer_sealed(tick, the sealed blob in `slot`): 0, or a peer links' stop.
pub fn peer_sealed(tick: u64, slot: usize) -> c_uint {
    let blob = STATE.reports.with_mut(|reports| reports[slot].blob.as_ptr());
    peer_sealed_c(tick, blob)
}

/// Copies client `i`'s blob of the permit in `slot` to the gate's inputs (C's memcpy of strlen + 1 bytes).
pub fn copy_permit_blob_to_input(slot: usize, i: c_uint) {
    let blob = STATE.permits.with_mut(|permits| permits[slot].blobs[i as usize].as_ptr());
    input_copy_c(i, blob);
}

/// sync_view_receive of a datagram: true when it was this client's NGSYNC.
pub fn receive_sync_view(text: &[u8]) -> bool {
    sync_view_receive_c(text.as_ptr().cast(), text.len()) != 0
}

/// trate_field of the text after the prefix: the entry's length (0: none), negative when malformed.
pub fn rate_field(text: &[u8], entry: &mut RateEntry) -> c_int {
    rate_field_c(text.as_ptr().cast(), text.len(), entry)
}

/// peer_on(): peer links are on.
pub fn peer_on() -> bool {
    peer_on_c() != 0
}

/// peer_holds(tick): peer links hold the tick back.
pub fn peer_holds(tick: u64) -> bool {
    peer_holds_c(tick) != 0
}

/// peer_socket != INVALID_SOCKET.
pub fn peer_socket_open() -> bool {
    peer_socket_open_c() != 0
}

/// closed_window(): the game window was closed.
pub fn window_closed() -> bool {
    closed_window_c() != 0
}

/// JOIN_UNSEALED_OK(source): a hot joiner's unsealed tick (0 for gates without the join).
pub fn join_unsealed_ok(source: u64) -> bool {
    join_unsealed_ok_c(source) != 0
}

x4::c_api! {
    module "core/net/lookahead" prefix x4la;
    state {
        lookahead_reports: [Report; 33] = STATE.reports;
        lookahead_permits: [Permit; 33] = STATE.permits;
        lookahead_ready: u64 = STATE.ready;
        lookahead_ahead_max: u64 = STATE.ahead_max_ticks;
        lookahead_idle: u64 = STATE.idle;
        lookahead_resends: u64 = STATE.resends;
        lookahead_stale: u64 = STATE.stale;
        lookahead_duplicates: u64 = STATE.duplicates;
        lookahead_dropped: c_uint = STATE.dropped_mask;
        lookahead_redundant: c_uint = STATE.redundant;
        lookahead_copies: u64 = STATE.copies;
    }
    functions {
        fn lookahead_decimal(s: *const c_char, n: usize, out: *mut u64) -> usize = decimal_c(s, n, out);
        fn lookahead_reset() = reset();
        fn lookahead_seal(tick: u64, packet: *const c_char, length: usize, blob: *const c_char) -> c_int =
            flag(seal(tick, packet_of(packet, length), cstr(blob)));
        fn lookahead_send(r: *mut Report, now: u64) = send(report_slot(r), now);
        fn lookahead_send_new(tick: u64, now: u64) = send_new(tick, now);
        fn lookahead_resend(completed: u64, now: u64) = resend_overdue(completed, now);
        fn lookahead_permit_receive(reply: *const c_char, length: usize, completed: u64) -> c_int =
            receive_permit(datagram(reply, length), completed);
        fn lookahead_take(tick: u64) -> c_int = take(tick);
        fn lookahead_stop(reply: *const c_char, length: usize, completed: u64) -> c_int =
            flag(is_stop((!reply.is_null()).then(|| slice(reply.cast::<u8>(), length)), completed));
        fn lookahead_datagram(reply: *mut c_char, count: c_int) -> c_uint = datagram_c(reply, count);
        fn lookahead_drain(reply: *mut c_char, capacity: usize) -> c_uint = drain(reply_buffer(reply, capacity));
        fn lookahead_wait(reply: *mut c_char, capacity: usize) -> c_uint = wait(reply_buffer(reply, capacity));
        fn lookahead_frame(packet: *const c_char, length: usize, reply: *mut c_char, capacity: usize) -> c_uint =
            frame(packet_of(packet, length), reply_buffer(reply, capacity));
        fn lookahead_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
    }
    imports {
        fn session_token() -> CText = "secret";
        fn own_slot() -> u32 = "stats.slot";
        fn completed_tick() -> u64 = "stats.completed";
        fn count_wait() = "(void)++stats.waits";
        fn wait_game_time() -> f64 = "stats.game";
        fn wait_game_delta() -> f64 = "stats.wait_game_delta";
        fn set_wait_game_delta(delta: f64) = "(void)(stats.wait_game_delta = delta)";
        fn window_k() -> u32 = "wire_lookahead";
        fn clients() -> u32 = "wire_clients";
        fn session_timeout_ms() -> u32 = "timeout_ms";
        fn relay_socket() -> usize = "(size_t)connection";
        fn blob_proposal_c() -> *const c_char = "blob_proposal";
        fn input_copy_c(i: c_uint, blob: *const c_char) = "(void)memcpy(blob_inputs[i], blob, strlen(blob) + 1)";
        fn proposal_any_c() -> *const c_char = "gate_proposal_any";
        fn blob_valid_c(s: *const c_char, n: usize) -> c_int = "gate_blob_valid(s, n)";
        fn permit_blobs_c(reply: *const c_char, length: usize, prefix: *const c_char, slot: c_uint, clients: c_uint,
                          own: *const c_char, blobs: *mut [c_char; 481]) -> c_int =
            "gate_permit_blobs(reply, length, prefix, slot, clients, own, blobs)";
        fn wire_send_c(data: *const c_char, n: usize) -> c_int = "gate_wire_send(data, n)";
        fn wire_recv_c(reply: *mut c_char, capacity: c_int) -> c_int = "gate_wire_recv(reply, capacity)";
        fn crypto_stop() -> u32 = "wcg.stop";
        fn peer_reset() = "peer_reset()";
        fn peer_on_c() -> c_int = "peer_on()";
        fn peer_resend_from(from: u64) -> u64 = "peer_resend_from(from)";
        fn peer_permit_c(tick: u64, blobs: *mut [c_char; 481]) -> c_int = "peer_permit(tick, blobs)";
        fn peer_holds_c(tick: u64) -> c_int = "peer_holds(tick)";
        fn peer_take(tick: u64) -> c_int = "peer_take(tick)";
        fn peer_poll(now: u64) -> u32 = "peer_poll(now)";
        fn peer_sealed_c(tick: u64, blob: *const c_char) -> u32 = "peer_sealed(tick, blob)";
        fn peer_block(ms: u32, reason: &mut u32) -> c_int = "peer_block(ms, reason)";
        fn peer_socket_open_c() -> c_int = "peer_socket != INVALID_SOCKET";
        fn rate_field_c(s: *const c_char, n: usize, entry: &mut RateEntry) -> c_int = "trate_field(s, n, entry)";
        fn rate_note(entry: &RateEntry, completed: u64) -> u32 = "trate_note(entry, completed)";
        fn sync_view_receive_c(reply: *const c_char, length: usize) -> c_int = "sync_view_receive(reply, length)";
        fn sync_view_reset() = "sync_view_reset()";
        fn join_unsealed_ok_c(source: u64) -> c_int = "JOIN_UNSEALED_OK(source)";
        fn pilot_drop_note(mask: u32, tick: u64) = "pilot_drop_note(mask, tick)";
        fn closed_window_c() -> c_int = "closed_window()";
        fn step_watch_wait() = "swatch_wait()";
        fn step_watch_waited() = "swatch_waited()";
    }
    constants {
        LOOKAHEAD_RING = RING;
        LOOKAHEAD_STOP_AHEAD = STOP_AHEAD;
        LOOKAHEAD_STOP_CONFLICT = STOP_CONFLICT;
        LOOKAHEAD_RESEND_MS = RESEND_MS;
        LOOKAHEAD_STOP_DROPPED = STOP_DROPPED;
        LOOKAHEAD_REDUNDANT = REDUNDANT;
        PEER_STOP_MISMATCH = STOP_PEER_MISMATCH;
        TRATE_STOP_REASON = STOP_RATE_REFUSED;
    }
    layouts {
        type lookahead_report = Report { tick: tick, sent: sent_ms, length: length, used: used, packet: packet,
                                         blob: blob };
        type lookahead_permit = Permit { tick: tick, used: used, mask: mask, blobs: blobs };
        type trate_entry = RateEntry { epoch: epoch, start: start, hz: hz };
    }
}
