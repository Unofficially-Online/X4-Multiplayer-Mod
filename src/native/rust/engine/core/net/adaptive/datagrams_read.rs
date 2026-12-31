//! The receive side: one datagram read into a stop reason (the sync view, NGSTOP, NGFWD, NGFWDW, NGDROP, NGPING
//! answered with NGPONG and the hold time, NGGO), the socket drained without blocking, and the wait for the next
//! tick's permit. Time values decide only stops, resends and the pong's hold, never which inputs a tick gets.
use x4::data::timer;
use x4::net::{RECV_TRANSIENT_LIMIT, is_idle_recv_error, is_recoverable_recv_error, recv_error_label};
use x4::{Row, image, math};

use super::c_api::count_ready;
use super::c_api::{
    completed_tick, decode_decimal, elapsed_us, own_slot, receive_bulk_lane, receive_sync_view,
    relay_bytes_queued, relay_recv, relay_send, session_timeout_ms, session_token, set_report_copies,
    set_wait_game_delta, step_watch_wait, step_watch_waited, wait_game_delta, wait_game_time, window_closed,
};
use super::copies_decode::receive_copy;
use super::directs_read::{Ready, drain_direct, receive_addresses, wait_either};
use super::entries_set::refuse;
use super::haves_answer::answer_have;
use super::heads_encode::{encode_head, usable};
use super::parts_join::receive_part;
use super::permits_apply::take;
use super::permits_decode::receive_permit;
use super::ports_renew::Ports;
use super::reports_write::{ask_lost, resend_overdue};
use super::state::STATE;
use super::types::{
    CARRY_MAX, DRAIN_MAX, FWD_TOP_MAX, HEAD_BYTES, PONG_BYTES, PONG_HELD_MAX_US, STOP_CLOCK_DRIFT,
    STOP_DROPPED, STOP_RELAY, STOP_SOCKET, STOP_TIMEOUT, STOP_WINDOW_CLOSED,
};
use crate::perf::sector_owner::in_wait;

/// Whether `text` is exactly `<kind>|5|<token>|<slot>|<decimal>` (C's adapt_matches); the decimal into `value` when
/// it has digits.
fn matches(text: &[u8], kind: &str, value: &mut u64) -> bool {
    let mut head = [0u8; HEAD_BYTES];
    let n = encode_head(kind, &mut head);
    let Some(head) = usable(&head, n) else {
        return false;
    };
    if text.len() <= head.len() || text[..head.len()] != *head {
        return false;
    }
    let digits = decode_decimal(&text[head.len()..], value);
    digits != 0 && head.len() + digits == text.len()
}

/// One datagram of `count` bytes in `reply`, read `held_us` after it may have arrived (C's adapt_datagram): 0 to go
/// on, else the stop reason. `reply[count]` becomes 0; a datagram with a 0 inside is ignored.
pub fn read_datagram(reply: &mut [u8], count: usize, held_us: u64) -> u32 {
    if count >= 24 && &reply[..4] == b"X4SA" {
        crate::perf::bubble_remerge::on_x4sa_datagram(&reply[..count]);
        return 0;
    }
    if reply[..count].starts_with(b"NGBRF|") {
        receive_bulk_lane(&reply[..count]); // bytes as they are (core/net/bulk_lane.h): no text, a 0 may stand in it
        return 0;
    }
    let mut value = 0;
    reply[count] = 0;
    if reply.iter().position(|&c| c == 0) != Some(count) {
        return 0;
    }
    let text = &reply[..count];
    if receive_sync_view(text) {
        return 0; // the relay's sync view: presentation only
    }
    if receive_bulk_lane(text) {
        return 0; // the bulk lane (core/net/bulk_lane.h): records beside the inputs
    }
    if matches(text, "NGSTOP", &mut value) {
        return if value <= completed_tick() { STOP_RELAY } else { 0 };
    }
    if text.starts_with(b"NGFWD|5|") {
        return receive_copy(text);
    }
    if text.starts_with(b"NGPART|5|") {
        return receive_part(text); // a permit too large for one packet (parts_join.rs)
    }
    if text.starts_with(b"NGP2PADDR|5|") {
        receive_addresses(text); // peer-to-peer paths: the others' candidates (directs_read.rs)
        return 0;
    }
    if text.starts_with(b"NGP2PHAVE|5|") {
        answer_have(text); // a drop's harvest: the copies of the slot to drop this client holds (haves_answer.rs)
        return 0;
    }
    if matches(text, "NGFWDW", &mut value) {
        // the relay's grant: wider only, within this client's rings
        if STATE.forward.get() != 0
            && value > u64::from(STATE.forward_top.get())
            && value <= u64::from(FWD_TOP_MAX)
        {
            STATE.forward_top.set(value as u32);
        }
        return 0;
    }
    if matches(text, "NGCARRY", &mut value) {
        // this line loses packets, or no longer (1): what a new report takes along
        if (1..=u64::from(CARRY_MAX)).contains(&value) {
            set_report_copies(value as u32);
        }
        return 0;
    }
    if matches(text, "NGDROP", &mut value) {
        refuse(c"dropped");
        return STOP_DROPPED;
    }
    if matches(text, "NGPING", &mut value) {
        answer_ping(value, held_us);
        return 0;
    }
    receive_permit(Some(text), completed_tick())
}

/// NGPONG|5|<token>|<slot>|<nonce>|<held_us> with plain send() (not the wire crypto), when it fits 128 bytes.
fn answer_ping(nonce: u64, held_us: u64) {
    let mut pong = [0u8; PONG_BYTES];
    let n = {
        let mut row = Row::begin(&mut pong);
        row.append_text("NGPONG|5|").append_ctext(session_token()).append_text("|");
        row.append_uint(own_slot()).append_text("|").append_u64(nonce).append_text("|");
        row.append_u64(if held_us > PONG_HELD_MAX_US { PONG_HELD_MAX_US } else { held_us });
        row.length()
    };
    if n > 0 && (n as usize) < PONG_BYTES {
        relay_send(&pong, n);
        STATE.pings.bump();
    }
}

/// Classify a failed UDP `recv` against the consecutive recoverable-error streak:
/// idle poll results return 0 without advancing `streak`; recoverable OS/ICMP errors retry up to
/// `RECV_TRANSIENT_LIMIT` consecutive errors before escalating to `STOP_SOCKET`; fatal errors stop at once.
fn classify_recv_error(error: i32, streak: &mut u32) -> u32 {
    if is_idle_recv_error(error) {
        return 0;
    }
    if is_recoverable_recv_error(error) {
        *streak = streak.saturating_add(1);
        if *streak < RECV_TRANSIENT_LIMIT {
            return 0;
        }
    }
    STOP_SOCKET
}

/// A failed receive's stop: idle and bounded recoverable OS/ICMP errors go on (0), fatal ones stop (8)
/// with a diagnostic label and the numeric OS error code recorded in `STATE.recv_err`.
fn receive_error_stop(error: i32) -> u32 {
    let mut streak = STATE.recv_err_streak.get();
    let stop = classify_recv_error(error, &mut streak);
    STATE.recv_err_streak.set(streak);
    if stop != 0 {
        STATE.recv_err.set(error);
        refuse(recv_error_label(error));
    }
    stop
}

/// Every datagram already queued, without blocking and at most DRAIN_MAX per call (C's adapt_drain); a ping's hold
/// is the time since the queue was last found empty. 0 or the stop reason.
pub fn drain(reply: &mut [u8]) -> u32 {
    super::paths_punch::poll(x4::net::tick_count_ms());
    let reason = drain_direct();
    if reason != 0 {
        return reason;
    }
    for _ in 0..DRAIN_MAX {
        let mut queued: u32 = 0;
        if relay_bytes_queued(&mut queued) != 0 {
            return 0;
        }
        let now = x4::os::performance_counter();
        if queued == 0 {
            STATE.empty_qpc.set(now);
            ask_lost(x4::net::tick_count_ms());
            return 0;
        }
        let Ok(count) = usize::try_from(relay_recv(reply)) else {
            return receive_error_stop(x4::net::last_error());
        };
        STATE.recv_err_streak.set(0);
        let reason = read_datagram(reply, count, elapsed_us(STATE.empty_qpc.get(), now));
        if reason != 0 {
            return reason;
        }
    }
    0
}

/// Wait for the common load only on the first permit. Never shorten a configured timeout.
pub fn wait_limit(want: u64, timeout: u32, first: u32) -> u64 {
    u64::from(if want <= 1 { timeout.max(first) } else { timeout })
}

/// Longest a wait goes on without a ping of the relay, milliseconds (the probe's MP_RELAY_SILENT_S). Real time: X4
/// draws no frame while a permit is waited for, so nothing that runs in X4's frames can count it.
const SILENT_MS: u32 = 60000;

/// True when the wait must end: a relay that lives pings every waiting player several times a second, so one that went
/// silent is gone, or this PC's connection is, and the permit will not come. `pinged`: the relay has pinged this player
/// (a player who joins a running game has permits to wait for before its first ping).
fn relay_gone(want: u64, pinged: bool, silent_ms: u64, timeout: u32) -> bool {
    (want <= 1 || pinged) && silent_ms > u64::from(timeout.min(SILENT_MS))
}

/// Waits for the permit of completed+1 and takes it (C's adapt_wait): 0 when taken, otherwise the stop reason. A line
/// that is not heard any more gets a second port meanwhile (ports_renew.rs); one port is left behind the wait.
pub fn wait(reply: &mut [u8]) -> u32 {
    let mut ports = Ports::one();
    let stop = wait_by(reply, &mut ports);
    ports.end(completed_tick().wrapping_add(1), stop);
    stop
}

/// The wait itself.
fn wait_by(reply: &mut [u8], ports: &mut Ports) -> u32 {
    let want = completed_tick().wrapping_add(1);
    let start_ms = x4::net::tick_count_ms();
    let mut heard = (STATE.pings.get(), start_ms); // the pings answered, and when the newest one was
    let mut blocked = false;
    loop {
        let now_ms = x4::net::tick_count_ms();
        let drift = math::fabs(image::load_value::<f64>(&timer::global::GAME_TIME) - wait_game_time());
        if drift > wait_game_delta() {
            set_wait_game_delta(drift);
        }
        if drift > 0.0 {
            return STOP_CLOCK_DRIFT;
        }
        if window_closed() {
            return STOP_WINDOW_CLOSED;
        }
        ports.look(want > 1 && heard.0 != 0, heard.1, now_ms);
        let reason = drain(reply);
        if reason != 0 {
            return reason;
        }
        let reason = take(want);
        if reason == 1 {
            if !blocked {
                count_ready();
            }
            return 0;
        }
        if reason != 0 {
            return reason - 1;
        }
        let limit = wait_limit(want, session_timeout_ms(), super::c_api::first_timeout_ms());
        if now_ms.wrapping_sub(start_ms) > limit {
            return STOP_TIMEOUT;
        }
        if STATE.pings.get() != heard.0 {
            heard = (STATE.pings.get(), now_ms);
        }
        if relay_gone(want, heard.0 != 0, now_ms.wrapping_sub(heard.1), session_timeout_ms()) {
            refuse(c"relay_silent");
            return STOP_TIMEOUT;
        }
        resend_overdue(completed_tick(), now_ms);
        blocked = true;
        // An owner of sectors has something to read (perf/sector_owner/in_wait): a portion of it, then the queue again.
        if in_wait::read(u64::MAX) {
            continue;
        }
        // The queue was just found empty: what this receive returns arrived while it blocked (held 0).
        step_watch_wait();
        // With peer-to-peer paths a direct copy wakes the wait too; off, Ready::Relay at once (the receive as before).
        let ready = wait_either();
        if ready != Ready::Relay {
            step_watch_waited();
            if ready == Ready::Nothing {
                STATE.empty_qpc.set(x4::os::performance_counter());
                STATE.idle.bump();
            }
            continue; // the next turn drains the P2P socket and tries the tick again
        }
        let count = relay_recv(reply);
        let recv_error = if count < 0 { x4::net::last_error() } else { 0 };
        step_watch_waited(); // diagnostics/watches/step_watch.h: the relay's wait
        let Ok(count) = usize::try_from(count) else {
            let stop = receive_error_stop(recv_error);
            if stop != 0 {
                return stop;
            }
            STATE.empty_qpc.set(x4::os::performance_counter());
            STATE.idle.bump();
            continue;
        };
        STATE.recv_err_streak.set(0);
        let reason = read_datagram(reply, count, 0);
        if reason != 0 {
            return reason;
        }
    }
}

/// Checks that only the first permit can use the longer startup timeout.
#[test]
fn first_permit_only() {
    assert_eq!(wait_limit(1, 300000, 0), 300000);
    assert_eq!(wait_limit(0, 300000, 900000), 900000);
    assert_eq!(wait_limit(1, 300000, 900000), 900000);
    assert_eq!(wait_limit(2, 300000, 900000), 300000);
    assert_eq!(wait_limit(1, 300000, 1000), 300000);
}

/// Checks that a wait ends for a silent relay after a minute: the first permit's always, a later one's once the relay
/// has pinged this player.
#[test]
fn silent_relay_ends_the_wait() {
    assert!(!relay_gone(1, false, 60000, 300000));
    assert!(relay_gone(1, false, 60001, 300000));
    assert!(relay_gone(0, false, 60001, 300000));
    assert!(!relay_gone(2, false, 200000, 300000));
    assert!(!relay_gone(18870, true, 60000, 300000));
    assert!(relay_gone(18870, true, 60001, 300000));
    assert!(relay_gone(1, true, 301, 300));
}

/// Checks idle and recoverable UDP receive errors retry up to RECV_TRANSIENT_LIMIT while fatal errors stop.
#[test]
fn transient_recv_errors_continue_fatal_ones_stop() {
    use x4::net::{
        WSA_IO_PENDING, WSAECONNABORTED, WSAECONNREFUSED, WSAECONNRESET, WSAEHOSTUNREACH, WSAEINTR,
        WSAEMSGSIZE, WSAENETDOWN, WSAENETRESET, WSAENETUNREACH, WSAENOBUFS, WSAENOTSOCK, WSAETIMEDOUT,
        WSAEWOULDBLOCK, is_transient_recv_error,
    };
    for idle in [WSAETIMEDOUT, WSAEWOULDBLOCK, WSAEINTR] {
        assert!(is_transient_recv_error(idle));
        let mut streak = RECV_TRANSIENT_LIMIT - 1;
        assert_eq!(classify_recv_error(idle, &mut streak), 0);
        assert_eq!(streak, RECV_TRANSIENT_LIMIT - 1);
    }
    for recoverable in [
        WSA_IO_PENDING,
        WSAEMSGSIZE,
        WSAENETDOWN,
        WSAENETUNREACH,
        WSAENETRESET,
        WSAECONNABORTED,
        WSAECONNRESET,
        WSAENOBUFS,
        WSAECONNREFUSED,
        WSAEHOSTUNREACH,
    ] {
        assert!(is_transient_recv_error(recoverable));
        let mut streak = 0;
        for _ in 1..RECV_TRANSIENT_LIMIT {
            assert_eq!(classify_recv_error(recoverable, &mut streak), 0);
        }
        assert_eq!(classify_recv_error(recoverable, &mut streak), STOP_SOCKET);
    }
    for fatal in [0, WSAENOTSOCK] {
        assert!(!is_transient_recv_error(fatal));
        let mut streak = 0;
        assert_eq!(classify_recv_error(fatal, &mut streak), STOP_SOCKET);
    }
}
