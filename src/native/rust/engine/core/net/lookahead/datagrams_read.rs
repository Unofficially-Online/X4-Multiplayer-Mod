//! The receive side: one datagram read into a stop reason, the socket drained without blocking every frame, and the
//! wait for the next tick's permit. Time values decide only stops and resends, never which inputs a tick gets.
use x4::data::timer;
use x4::net::{RECV_TRANSIENT_LIMIT, is_idle_recv_error, is_recoverable_recv_error};
use x4::{image, math};

use super::c_api::{
    STOP_PEER_MISMATCH, STOP_RATE_REFUSED, completed_tick, crypto_stop, peer_block, peer_poll,
    peer_socket_open, receive_sync_view, relay_bytes_queued, session_timeout_ms, set_wait_game_delta,
    step_watch_wait, step_watch_waited, wait_game_delta, wait_game_time, window_closed, wire_recv,
};
use super::notices_decode::{is_drop_notice, is_stop};
use super::permits_apply::take;
use super::permits_decode::receive_permit;
use super::reports_write::resend_overdue;
use super::state::STATE;
use super::types::{
    DRAIN_MAX, PEER_BLOCK_MS, PERMIT_AHEAD, PERMIT_CONFLICT, PERMIT_DROPPED, PERMIT_OWN_CHANGED,
    PERMIT_PEER_MISMATCH, PERMIT_RATE_REFUSED, STOP_AHEAD, STOP_CLOCK_DRIFT, STOP_CONFLICT, STOP_DROPPED,
    STOP_OWN_PROPOSAL, STOP_RELAY, STOP_SOCKET, STOP_TIMEOUT, STOP_WINDOW_CLOSED,
};

/// One received datagram of `count` bytes at the start of `reply` (C's lookahead_datagram): 0 to go on, otherwise
/// the stop reason. `reply[count]` becomes 0; a datagram with a 0 inside is ignored.
pub fn read_datagram(reply: &mut [u8], count: usize) -> u32 {
    reply[count] = 0;
    if reply.iter().position(|&c| c == 0) != Some(count) {
        return 0;
    }
    let text = &reply[..count];
    if receive_sync_view(text) {
        return 0;
    }
    if is_stop(Some(text), completed_tick()) {
        return STOP_RELAY;
    }
    if is_drop_notice(Some(text)) {
        return STOP_DROPPED;
    }
    match receive_permit(Some(text), completed_tick()) {
        PERMIT_OWN_CHANGED => STOP_OWN_PROPOSAL,
        PERMIT_AHEAD => STOP_AHEAD,
        PERMIT_CONFLICT => STOP_CONFLICT,
        PERMIT_PEER_MISMATCH => STOP_PEER_MISMATCH,
        PERMIT_DROPPED => STOP_DROPPED,
        PERMIT_RATE_REFUSED => STOP_RATE_REFUSED,
        _ => 0,
    }
}

/// A failed receive's stop: idle and bounded recoverable OS/ICMP errors go on (0), fatal ones stop (8).
fn receive_error_stop(error: i32) -> u32 {
    if is_idle_recv_error(error) {
        return 0;
    }
    if is_recoverable_recv_error(error) {
        let streak = STATE.recv_err_streak.get().saturating_add(1);
        STATE.recv_err_streak.set(streak);
        if streak < RECV_TRANSIENT_LIMIT {
            return 0;
        }
    }
    STOP_SOCKET
}

/// Every datagram already queued, without blocking and at most DRAIN_MAX per call (C's lookahead_drain): held
/// permits are counted when they arrive, and a relay stop is seen next frame. 0 or the stop reason.
pub fn drain(reply: &mut [u8]) -> u32 {
    for _ in 0..DRAIN_MAX {
        let mut queued: u32 = 0;
        if relay_bytes_queued(&mut queued) != 0 || queued == 0 {
            return 0;
        }
        let Ok(count) = usize::try_from(wire_recv(reply)) else {
            return receive_error_stop(x4::net::last_error());
        };
        STATE.recv_err_streak.set(0);
        let stop = crypto_stop();
        if stop != 0 {
            return stop; // wire crypto: an authentic datagram with invalid content
        }
        let reason = read_datagram(reply, count);
        if reason != 0 {
            return reason;
        }
    }
    0
}

/// Waits for the permit of completed+1 and takes it (C's lookahead_wait): 0 when taken, otherwise the stop reason.
pub fn wait(reply: &mut [u8]) -> u32 {
    let want = completed_tick().wrapping_add(1);
    let start_ms = x4::net::tick_count_ms();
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
        let mut reason = drain(reply);
        if reason == 0 {
            reason = peer_poll(now_ms);
        }
        if reason != 0 {
            return reason;
        }
        if take(want) != 0 {
            if !blocked {
                STATE.ready.bump();
            }
            return 0;
        }
        if now_ms.wrapping_sub(start_ms) > u64::from(session_timeout_ms()) {
            return STOP_TIMEOUT;
        }
        resend_overdue(completed_tick(), now_ms);
        let stop = crypto_stop();
        if stop != 0 {
            return stop;
        }
        blocked = true;
        if peer_socket_open() {
            // peer links: wake on either socket
            step_watch_wait();
            let ready = peer_block(PEER_BLOCK_MS, &mut reason);
            step_watch_waited(); // diagnostics/watches/step_watch.h: the relay's wait
            if reason != 0 {
                return reason;
            }
            if ready < 0 {
                return STOP_SOCKET;
            }
            if ready == 0 {
                STATE.idle.bump();
            }
            continue;
        }
        step_watch_wait();
        let count = wire_recv(reply);
        let recv_error = if count < 0 { x4::net::last_error() } else { 0 };
        step_watch_waited();
        let Ok(count) = usize::try_from(count) else {
            let stop = receive_error_stop(recv_error);
            if stop != 0 {
                return stop;
            }
            STATE.idle.bump();
            continue;
        };
        STATE.recv_err_streak.set(0);
        let stop = crypto_stop();
        if stop != 0 {
            return stop;
        }
        let reason = read_datagram(reply, count);
        if reason != 0 {
            return reason;
        }
    }
}
