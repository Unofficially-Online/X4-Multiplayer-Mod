//! What the C unit sees of protocol 5 while C code still reads it (tools/dev/rust_shell.py), and one import per gate
//! global and neighbour call: the gate's stats and session, the wire, lookahead's reports and decimals, the step
//! rate, the sync view, the input times, the step watch, peer links, the pilot modules, and the variables C
//! neighbours declare before this module (adaptive/c_shared.h).
use x4::CText;
use x4::c::*;
use x4::lua::Lua;
use x4::net::{INVALID_SOCKET, SocketAddress};

use crate::core::net::wire::PERMIT_MAX;

use super::copies_decode::receive_copy;
use super::copies_resolve::window;
use super::datagrams_read::{drain, read_datagram, wait, wait_limit};
use super::entries_set::{adopt, join_adopt, join_snapshot};
use super::entries_verify::entry_valid;
use super::lua_export;
use super::permits_apply::{held, quiet_check, take};
use super::permits_decode::{OwnProposal, receive_permit};
use super::protocol_arm::{arm, arm_forward};
use super::reports_write::resend_overdue;
use super::schedule_resolve::{first_affected, is_quiet, lag_of, next_source};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{
    CARRY_FIRST, CARRY_MAX, ENTRIES, EPOCH_MAX, Entry, FWD_RING, LOOK, PART_TEXT, PARTS_RING, PILOT_MAX,
    Permit, RESEND_MS, RING, RateEntry, STOP_DROPPED, STOP_FORWARD, STOP_FORWARD_TWICE, STOP_PILOT,
    STOP_PLAN, STOP_QUIET, STOP_SOURCE,
};
use super::{frame, reset};

/// The blocking receive of a new port, milliseconds (RECEIVE_TIMEOUT_MS in core/gate/gates_start.rs).
const LINE_RECEIVE_MS: u32 = 25;
/// Stop: a permit beyond the window or off the source window (lookahead's LOOKAHEAD_STOP_AHEAD).
pub const STOP_AHEAD: u32 = 102;
/// Stop: two different permits for one tick (lookahead's LOOKAHEAD_STOP_CONFLICT).
pub const STOP_CONFLICT: u32 = 103;
/// Stop: a step-rate entry refused (core/tick_rate.h's TRATE_STOP_REASON).
pub const STOP_RATE_REFUSED: u32 = 232;

/// A datagram C passes as (pointer, length): None for NULL; a length no permit has is passed empty (C refuses it
/// before reading a byte).
fn datagram<'a>(reply: *const c_char, length: usize) -> Option<&'a [u8]> {
    if reply.is_null() {
        return None;
    }
    Some(if length < PERMIT_MAX as usize { slice(reply.cast::<u8>(), length) } else { &[] })
}

/// An NGFWD datagram C passes as (pointer, length): C reads its head only when it is longer than the head, so a
/// NULL text ends the process there as C's first read would.
fn copy_datagram<'a>(reply: *const c_char, length: usize) -> &'a [u8] {
    assert!(!reply.is_null() || length == 0, "adapt_fwd_receive: reply");
    slice(reply.cast::<u8>(), length)
}

/// A report datagram C passes to adapt_frame: None for NULL; a length lookahead_seal refuses (0 or
/// >= GATE_STATE_MAX) empty.
fn packet_of<'a>(packet: *const c_char, length: usize) -> Option<&'a [u8]> {
    if packet.is_null() {
        return None;
    }
    let max = crate::core::net::wire::STATE_MAX as usize;
    Some(if length < max { slice(packet.cast::<u8>(), length) } else { &[] })
}

/// The caller's receive buffer of `capacity` bytes (adapt_drain, adapt_wait, adapt_frame).
fn reply_buffer<'a>(reply: *mut c_char, capacity: usize) -> &'a mut [u8] {
    slice_mut(reply.cast::<u8>(), capacity)
}

/// adapt_datagram for C: `count` bytes and the 0 C writes after them.
fn datagram_c(reply: *mut c_char, count: c_int, held_us: u64) -> c_uint {
    let count = usize::try_from(count).expect("count");
    read_datagram(slice_mut(reply.cast::<u8>(), count + 1), count, held_us)
}

/// adapt_status for C: C's snprintf needs a buffer when the capacity is not 0.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "adapt_status: out");
    let mut row = x4::Row::begin_c(out, capacity);
    write_status(&mut row, capacity)
}

/// The entry a C pointer names, copied (C faults on NULL; the copy reads what C reads, even when it points into
/// the schedule ring adopt writes).
fn entry_of(e: *const Entry) -> Entry {
    *refer(e).expect("e")
}

/// lookahead_decimal of the start of `s`: the digits used; `out` set only when there were some.
pub fn decode_decimal(s: &[u8], out: &mut u64) -> usize {
    decimal_c(s.as_ptr().cast(), s.len(), out)
}

/// gate_blob_span of a blob's hex text: even length, at most 480 characters, lowercase hex only.
pub fn blob_span(text: &[u8]) -> bool {
    blob_span_c(text.as_ptr().cast(), text.len()) != 0
}

/// gate_wire_send of a datagram (the hellos).
pub fn wire_send(data: &[u8]) {
    wire_send_c(data.as_ptr().cast(), data.len());
}

/// send(connection, data, n, 0): the pong, plain (not through the wire crypto).
pub fn relay_send(data: &[u8], n: c_int) {
    x4::net::send_bytes(relay_socket(), data, n);
}

/// recv(connection, reply, (int)capacity - 1, 0): the bytes received, or negative.
pub fn relay_recv(reply: &mut [u8]) -> c_int {
    let room = (reply.len() as c_int).wrapping_sub(1);
    x4::net::recv_bytes(relay_socket(), reply, room)
}

/// A new UDP port towards the relay the gate speaks to, set up as the gate's first one (core/gate/gates_start.rs), or
/// INVALID_SOCKET.
pub fn line_open() -> usize {
    let (mut relay, mut size) = (SocketAddress::ZERO, core::mem::size_of::<SocketAddress>() as i32);
    if x4::net::peer_address(relay_socket(), &mut relay, &mut size) != 0 {
        return INVALID_SOCKET;
    }
    x4::net::open_udp_to(&relay, LINE_RECEIVE_MS)
}

/// `socket` is the gate's from now on; the one that was (INVALID_SOCKET: the session's end took it).
pub fn line_swap(socket: usize) -> usize {
    line_swap_c(socket)
}

/// Waits until no lane sends by a socket taken away (as links_close.rs before it closes the gate's).
pub fn sends_settled() {
    x4::ahead::settle(x4::ahead::SENDS);
}

/// ioctlsocket(connection, FIONREAD, &queued) on the relay's socket: 0 with the bytes waiting, or SOCKET_ERROR.
pub fn relay_bytes_queued(queued: &mut u32) -> i32 {
    x4::net::bytes_queued(relay_socket(), queued)
}

/// ft_us(begin, end): microseconds between two performance counter values (the pong's hold).
pub fn elapsed_us(begin: i64, end: i64) -> u64 {
    elapsed_us_c(LargeInteger(begin), LargeInteger(end))
}

/// Whether lookahead's report slot holds the report of `tick`.
pub fn report_holds(slot: usize, tick: u64) -> bool {
    report_holds_c(slot, tick) != 0
}

/// The sealed proposal of lookahead's report slot (hex, read with strlen).
pub fn report_blob(slot: usize) -> &'static [u8] {
    cstr(report_blob_c(slot)).expect("lookahead_reports blob")
}

/// GetTickCount64 of the last send of lookahead's report slot.
pub fn report_sent_ms(slot: usize) -> u64 {
    report_sent_c(slot)
}

/// lookahead_send of the report in `slot` (C passes `&lookahead_reports[t % LOOKAHEAD_RING]`).
pub fn report_send(slot: usize, now_ms: u64) {
    report_send_c(slot, now_ms);
}

/// lookahead_seal of the completed tick's report with the gate's blob_proposal (`packet`: None = NULL).
pub fn seal_report(tick: u64, packet: Option<&[u8]>) -> bool {
    match packet {
        None => seal_c(tick, core::ptr::null(), 0) != 0,
        Some(packet) => seal_c(tick, packet.as_ptr().cast(), packet.len()) != 0,
    }
}

/// gate_permit_blobs over a permit: its canonical prefix (copied 0-terminated, shorter than PREFIX_BYTES), this
/// client's own proposal, the parsed blobs into the module's scratch rows.
pub fn permit_blobs(reply: &[u8], prefix: &[u8], slot: c_uint, clients: c_uint, own: OwnProposal) -> c_int {
    let mut text = [0u8; super::types::PREFIX_BYTES];
    text[..prefix.len()].copy_from_slice(prefix);
    let own = match own {
        OwnProposal::Empty => c"".as_ptr(),
        OwnProposal::Any => proposal_any_c(),
        OwnProposal::Sealed(ring) => report_blob_c(ring),
    };
    let blobs = STATE.scratch.as_ptr().cast::<[c_char; 481]>();
    permit_blobs_c(reply.as_ptr().cast(), reply.len(), text.as_ptr().cast(), slot, clients, own, blobs)
}

/// Copies client `i`'s blob row to the gate's inputs (C's memcpy of strlen + 1 bytes).
pub fn copy_input(i: c_uint, blob: &[c_char; 481]) {
    copy_input_c(i, blob.as_ptr());
}

/// Whether the gate's own proposal for this frame is empty (C's `!blob_proposal[0]`).
pub fn own_proposal_empty() -> bool {
    own_proposal_first() == 0
}

/// sync_view_receive of a datagram: true when it was this client's NGSYNC.
pub fn receive_sync_view(text: &[u8]) -> bool {
    sync_view_receive_c(text.as_ptr().cast(), text.len()) != 0
}

/// blane_receive of a datagram: true when it was the bulk lane's (core/net/bulk_lane.h).
pub fn receive_bulk_lane(text: &[u8]) -> bool {
    bulk_lane_receive_c(text.as_ptr().cast(), text.len()) != 0
}

/// trate_field of the text after the mask: the entry's length (0: none), negative when malformed.
pub fn rate_field(text: &[u8], entry: &mut RateEntry) -> c_int {
    rate_field_c(text.as_ptr().cast(), text.len(), entry)
}

/// closed_window(): the game window was closed.
pub fn window_closed() -> bool {
    closed_window_c() != 0
}

/// peer_on(): peer links are on.
pub fn peer_on() -> bool {
    peer_on_c() != 0
}

/// `used`: the gate has started.
pub fn started() -> bool {
    started_c() != 0
}

/// wire_adaptive: protocol 5 is armed (C's variable, adaptive/c_shared.h).
pub fn protocol5_on() -> bool {
    protocol5_on_c() != 0
}

/// pilot_early: the pilot delay may be the lag (players/input/pilot_early.h).
pub fn pilot_early() -> bool {
    pilot_early_c() != 0
}

/// The pilot modules take wire records (C's adapt_pilot_armed: pilot_armed && pilot_source == PILOT_SOURCE_WIRE).
pub fn pilot_wire_armed() -> bool {
    pilot_wire_armed_c() != 0
}

/// predict_armed: the own prediction is armed.
pub fn predict_armed() -> bool {
    predict_armed_c() != 0
}

/// pearly_ready(): players/input/pilot_early.h can stage records early.
pub fn pearly_ready() -> bool {
    pearly_ready_c() != 0
}

/// pilot_config_valid(pilot_slot_count, pilot_source, pilot, pilot_start, pilot_stop, pilot_suppress).
pub fn pilot_config_valid(pilot: c_uint) -> bool {
    pilot_config_valid_c(pilot) != 0
}

/// pilot_delay_covers(PILOT_SOURCE_WIRE, pilot, k).
pub fn pilot_delay_covers_wire(pilot: c_uint, k: c_uint) -> bool {
    pilot_delay_covers_c(pilot, k) != 0
}

x4::c_api! {
    module "core/net/adaptive" prefix x4ad;
    state {
        adapt_kmax: c_uint = STATE.kmax;
        adapt_epoch: c_uint = STATE.epoch;
        adapt_mask: c_uint = STATE.dropped_mask;
        adapt_entries: [Entry; 32] = STATE.entries;
        adapt_follows: c_int = STATE.follows;
        adapt_cursor: u64 = STATE.cursor;
        adapt_permits: [Permit; 33] = STATE.permits;
        adapt_forward: c_int = STATE.forward;
        adapt_fwd_top: c_uint = STATE.forward_top;
        adapt_final: u64 = STATE.final_tick;
        adapt_fwd_runs: u64 = STATE.copy_runs;
        adapt_fwd_checked: u64 = STATE.copies_checked;
        adapt_fwd_received: u64 = STATE.copies_received;
        adapt_fwd_dupes: u64 = STATE.copy_duplicates;
        adapt_fwd_stale: u64 = STATE.copies_stale;
        adapt_parts_hellos: u64 = STATE.parts_hellos;
        adapt_parts_received: u64 = STATE.parts_received;
        adapt_parts_joined: u64 = STATE.parts_joined;
        adapt_lost_asked: u64 = STATE.lost_asked;
        adapt_ring_waits: u64 = STATE.ring_waits;
        adapt_pings: u64 = STATE.pings;
        adapt_gaps: u64 = STATE.gaps;
        adapt_resends: u64 = STATE.resends;
        adapt_stale: u64 = STATE.stale;
        adapt_duplicates: u64 = STATE.duplicates;
        adapt_ahead_max: u64 = STATE.ahead_max_ticks;
        adapt_why: CText = STATE.why;
    }
    functions {
        fn adapt_reset() = reset();
        fn adapt_fwd_window() -> u64 = window();
        fn adapt_fwd_receive(reply: *const c_char, length: usize) -> c_uint =
            receive_copy(copy_datagram(reply, length));
        fn adapt_lag(c: u64) -> c_uint = lag_of(c);
        fn adapt_quiet(c: u64) -> c_int = flag(is_quiet(c));
        fn adapt_next_source(c: u64) -> u64 = next_source(c);
        fn adapt_first_affected(i: c_uint) -> u64 = first_affected(i);
        fn adapt_entry_valid(e: *const Entry) -> c_int = flag(entry_valid(&entry_of(e)));
        fn adapt_adopt(e: *const Entry, completed: u64) -> c_uint = adopt(&entry_of(e), completed);
        fn adapt_permit_receive(reply: *const c_char, length: usize, completed: u64) -> c_uint =
            receive_permit(datagram(reply, length), completed);
        fn adapt_take(tick: u64) -> c_uint = take(tick);
        fn adapt_datagram(reply: *mut c_char, count: c_int, held_us: u64) -> c_uint = datagram_c(reply, count, held_us);
        fn adapt_drain(reply: *mut c_char, capacity: usize) -> c_uint = drain(reply_buffer(reply, capacity));
        fn adapt_resend(completed: u64, now: u64) = resend_overdue(completed, now);
        fn adapt_wait_limit(want: u64) -> u64 = wait_limit(want, session_timeout_ms(), first_timeout_ms());
        fn adapt_wait(reply: *mut c_char, capacity: usize) -> c_uint = wait(reply_buffer(reply, capacity));
        fn adapt_held(tick: u64) -> c_int = flag(held(tick));
        fn adapt_quiet_check() -> c_uint = quiet_check();
        fn adapt_frame(packet: *const c_char, length: usize, reply: *mut c_char, capacity: usize) -> c_uint =
            frame(packet_of(packet, length), reply_buffer(reply, capacity));
        fn adapt_forward_configure(on: c_int) -> c_int = flag(arm_forward(on != 0));
        fn adapt_configure(kmax: c_uint) -> c_int = flag(arm(kmax));
        fn adapt_join_snapshot(entry_start: *mut u64, cursor: *mut u64, kmax: *mut c_uint, epoch: *mut c_uint,
                               lag: *mut c_uint, pilot: *mut c_uint, mask: *mut c_uint, follows: *mut c_uint,
                               forward: *mut c_uint) -> c_int =
            flag(join_snapshot(
                slice_mut(entry_start, 1).first_mut().expect("entry_start"),
                slice_mut(cursor, 1).first_mut().expect("cursor"),
                slice_mut(kmax, 1).first_mut().expect("kmax"),
                slice_mut(epoch, 1).first_mut().expect("epoch"),
                slice_mut(lag, 1).first_mut().expect("lag"),
                slice_mut(pilot, 1).first_mut().expect("pilot"),
                slice_mut(mask, 1).first_mut().expect("mask"),
                slice_mut(follows, 1).first_mut().expect("follows"),
                slice_mut(forward, 1).first_mut().expect("forward"),
            ));
        fn adapt_join_adopt(base_tick: u64, entry_start: u64, cursor: u64, epoch: c_uint, lag: c_uint,
                            pilot: c_uint, mask: c_uint, follows: c_uint) -> c_int =
            flag(join_adopt(base_tick, entry_start, cursor, epoch, lag, pilot, mask, follows));
        fn adapt_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn adapt_push(l: *mut lua_State) = lua_export::push_poll_fields(&mut Lua::from_c(l.cast()));
    }
    lua {
        lua_first_wait = lua_export::first_wait;
        lua_lookahead_adaptive = lua_export::lookahead_adaptive;
        lua_adaptive_forward = lua_export::adaptive_forward;
        lua_adaptive_status = lua_export::adaptive_status;
        lua_adaptive_plan = lua_export::adaptive_plan;
    }
    imports {
        fn session_token() -> CText = "secret";
        fn own_slot() -> u32 = "stats.slot";
        fn completed_tick() -> u64 = "stats.completed";
        fn issued_tick() -> u64 = "stats.issued";
        fn wait_game_time() -> f64 = "stats.game";
        fn wait_game_delta() -> f64 = "stats.wait_game_delta";
        fn set_wait_game_delta(delta: f64) = "(void)(stats.wait_game_delta = delta)";
        fn wire_version() -> c_int = "(int)wire_version";
        fn clients() -> u32 = "wire_clients";
        fn window_k() -> u32 = "wire_lookahead";
        fn set_window_k(k: u32) = "(void)(wire_lookahead = k)";
        fn first_timeout_ms() -> u32 = "first_wait_ms";
        fn set_first_timeout_ms(ms: u32) = "(void)(first_wait_ms = ms)";
        fn session_timeout_ms() -> u32 = "timeout_ms";
        fn relay_socket() -> usize = "(size_t)connection";
        fn line_swap_c(s: usize) -> usize =
            "(size_t)InterlockedExchange64((volatile LONG64 *)&connection, (LONG64)s)";
        fn started_c() -> c_int = "used";
        fn protocol5_on_c() -> c_int = "wire_adaptive";
        fn set_protocol5_on() = "(void)(wire_adaptive = 1)";
        fn source_tick() -> u64 = "adapt_source";
        fn set_source(tick: u64) = "(void)(adapt_source = tick)";
        fn source_set() -> c_int = "adapt_source_set";
        fn set_source_set(on: c_int) = "(void)(adapt_source_set = on)";
        fn ready_count() -> u64 = "adapt_ready";
        fn count_ready() = "(void)++adapt_ready";
        fn set_ready_count(n: u64) = "(void)(adapt_ready = n)";
        fn replay_flag() -> c_int = "adapt_replay";
        fn set_replay(on: c_int) = "(void)(adapt_replay = on)";
        fn replay_on_c() -> c_int = "adapt_replay";
        fn own_proposal_first() -> c_char = "blob_proposal[0]";
        fn copy_input_c(i: c_uint, blob: *const c_char) = "(void)memcpy(blob_inputs[i], blob, strlen(blob) + 1)";
        fn proposal_any_c() -> *const c_char = "gate_proposal_any";
        fn blob_span_c(s: *const c_char, n: usize) -> c_int = "gate_blob_span(s, n)";
        fn permit_blobs_c(reply: *const c_char, length: usize, prefix: *const c_char, slot: c_uint, clients: c_uint,
                          own: *const c_char, blobs: *mut [c_char; 481]) -> c_int =
            "gate_permit_blobs(reply, length, prefix, slot, clients, own, blobs)";
        fn wire_send_c(data: *const c_char, n: usize) -> c_int = "gate_wire_send(data, n)";
        fn decimal_c(s: *const c_char, n: usize, out: &mut u64) -> usize = "lookahead_decimal(s, n, out)";
        fn report_holds_c(slot: usize, tick: u64) -> c_int =
            "(lookahead_reports[slot].used && lookahead_reports[slot].tick == tick)";
        fn report_blob_c(slot: usize) -> *const c_char = "lookahead_reports[slot].blob";
        fn report_sent_c(slot: usize) -> u64 = "lookahead_reports[slot].sent";
        fn report_send_c(slot: usize, now: u64) = "lookahead_send(&lookahead_reports[slot], now)";
        fn seal_c(tick: u64, packet: *const c_char, length: usize) -> c_int =
            "lookahead_seal(tick, packet, length, blob_proposal)";
        fn send_new_report(tick: u64, now: u64) = "lookahead_send_new(tick, now)";
        fn report_copies() -> c_uint = "lookahead_redundant";
        fn set_report_copies(n: c_uint) = "(void)(lookahead_redundant = n)";
        fn report_copies_sent() -> u64 = "lookahead_copies";
        fn rate_field_c(s: *const c_char, n: usize, entry: &mut RateEntry) -> c_int = "trate_field(s, n, entry)";
        fn rate_note(entry: &RateEntry, completed: u64) -> u32 = "trate_note(entry, completed)";
        fn sync_view_receive_c(reply: *const c_char, length: usize) -> c_int = "sync_view_receive(reply, length)";
        fn bulk_lane_receive_c(reply: *const c_char, length: usize) -> c_int = "blane_receive(reply, length)";
        fn closed_window_c() -> c_int = "closed_window()";
        fn step_watch_wait() = "swatch_wait()";
        fn step_watch_waited() = "swatch_waited()";
        fn mark_permit_time(source: u64) = "itime_mark(ITIME_PERMIT, source)";
        fn mark_send_time(tick: u64) = "itime_mark(ITIME_SEND, tick)";
        fn elapsed_us_c(begin: LargeInteger, end: LargeInteger) -> u64 = "ft_us(begin, end)";
        fn peer_on_c() -> c_int = "peer_on()";
        fn pilot_early_c() -> c_int = "pilot_early";
        fn pilot_wire_armed_c() -> c_int = "(pilot_armed && pilot_source == PILOT_SOURCE_WIRE)";
        fn predict_armed_c() -> c_int = "predict_armed";
        fn pearly_ready_c() -> c_int = "pearly_ready()";
        fn pilot_config_valid_c(pilot: c_uint) -> c_int =
            "pilot_config_valid(pilot_slot_count, pilot_source, pilot, pilot_start, pilot_stop, pilot_suppress)";
        fn pilot_delay_covers_c(pilot: c_uint, k: c_uint) -> c_int = "pilot_delay_covers(PILOT_SOURCE_WIRE, pilot, k)";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn set_pilot_delay(delay: c_uint) = "(void)(pilot_delay = delay)";
        fn opred_delay_adopted() = "opred_delay_adopted()";
        fn set_pilot_delay_follows_lag() = "(void)(pilot_delay_of = adapt_lag, pilot_quiet_of = adapt_quiet)";
        fn pilot_drop_note(mask: u32, tick: u64) = "pilot_drop_note(mask, tick)";
        fn join_unsealed_ok_c(source: u64) -> c_int = "JOIN_UNSEALED_OK(source)";
    }
    constants {
        ADAPT_ENTRIES = ENTRIES;
        ADAPT_EPOCH_MAX = EPOCH_MAX;
        ADAPT_LOOK = LOOK;
        ADAPT_STOP_PLAN = STOP_PLAN;
        ADAPT_STOP_SOURCE = STOP_SOURCE;
        ADAPT_STOP_QUIET = STOP_QUIET;
        ADAPT_STOP_DROPPED = STOP_DROPPED;
        ADAPT_STOP_PILOT = STOP_PILOT;
        ADAPT_PILOT_MAX = PILOT_MAX;
        ADAPT_STOP_FORWARD = STOP_FORWARD;
        ADAPT_STOP_FORWARD_TWICE = STOP_FORWARD_TWICE;
        ADAPT_FWD_RING = FWD_RING;
        ADAPT_PART_TEXT = PART_TEXT;
        ADAPT_PARTS_RING = PARTS_RING;
        ADAPT_CARRY_MAX = CARRY_MAX;
        LOOKAHEAD_REDUNDANT = CARRY_FIRST;
        LOOKAHEAD_RING = RING;
        LOOKAHEAD_STOP_AHEAD = STOP_AHEAD;
        LOOKAHEAD_STOP_CONFLICT = STOP_CONFLICT;
        LOOKAHEAD_RESEND_MS = RESEND_MS;
        TRATE_STOP_REASON = STOP_RATE_REFUSED;
    }
    layouts {
        type adapt_entry = Entry { start: start, lag: lag, pilot: pilot };
        type adapt_permit = Permit { tick: tick, source: source, used: used, gap: gap, epoch: epoch, mask: mask,
                                     entry: entry, blobs: blobs };
        type trate_entry = RateEntry { epoch: epoch, start: start, hz: hz };
    }
}

/// adapt_replay: a journal replay (test only; C's variable, adaptive/c_shared.h).
pub fn replay_on() -> bool {
    replay_on_c() != 0
}

/// JOIN_UNSEALED_OK(source): a hot-joiner's replay permit before its handover tick (C's join_unsealed_ok).
pub fn join_unsealed_ok(source: u64) -> bool {
    join_unsealed_ok_c(source) != 0
}
