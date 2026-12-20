//! The first gated frame's handshake: HELLO until the relay's WELCOME, then NGKEYREQ until NGKEYS, each resent
//! every 100 ms, within the session's time-out.
use x4::net::{is_transient_recv_error, tick_count_ms};
use x4::{Row, crypto};

use crate::core::net::wire_crypto::{HELLO_BYTES, SID_BYTES, decode_welcome, encode_hello, unhex};

use super::c_api::{
    clients, own_slot, relay_socket, session_timeout_ms, session_token, window_closed, window_k, wire_version,
};
use super::datagrams_decode::receive_datagram;
use super::datagrams_encode::send_datagram;
use super::random_read::read_random;
use super::state::STATE;
use super::types::{
    INPUT_BYTES, KEYS_TEXT_BYTES, REQUEST_BYTES, RESEND_MS, STOP_HANDSHAKE, STOP_INVALID, STOP_SOCKET,
    STOP_WINDOW_CLOSED, wipe_copy,
};

/// Runs the handshake until keyed (C's wcg_establish): 0 when keyed; otherwise the stop reason (106 refused, 107
/// time-out, 6 window closed, 8 socket error, or a stop already set).
pub fn resolve_handshake() -> u32 {
    let w = &STATE.wcg;
    let slot = own_slot();
    if wire_version() != 3 || slot < 1 || slot > clients() {
        return STOP_INVALID;
    }
    if w.hs.get().state == 0 && !begin_handshake() {
        return STOP_INVALID;
    }
    let start = tick_count_ms();
    let mut last = 0u64;
    while w.keyed.get() == 0 {
        let now = tick_count_ms();
        if w.stop.get() != 0 {
            return w.stop.get();
        }
        if window_closed() {
            return STOP_WINDOW_CLOSED;
        }
        if now.wrapping_sub(start) > u64::from(session_timeout_ms()) {
            return STOP_HANDSHAKE;
        }
        if last == 0 || now.wrapping_sub(last) >= RESEND_MS {
            if w.established.get() == 0 {
                send_hello();
                w.hellos.bump();
            } else {
                if !send_key_request() {
                    return STOP_INVALID;
                }
                w.keyreqs.bump();
            }
            last = now;
        }
        let count;
        if w.established.get() == 0 {
            let input = STATE.input.bytes_mut();
            count = x4::net::recv_bytes(relay_socket(), input, INPUT_BYTES as i32);
            if count >= 0 {
                if accept_welcome(&input[..count as usize]) {
                    w.established.set(1);
                    last = 0;
                } else {
                    w.dropped.bump();
                }
                continue;
            }
        } else {
            count = receive_datagram(STATE.keys_text.bytes_mut(), KEYS_TEXT_BYTES as i32 - 1);
        }
        if count < 0 {
            if !is_transient_recv_error(x4::net::last_error()) {
                return STOP_SOCKET;
            }
        }
    }
    w.establish_ms.set(tick_count_ms().wrapping_sub(start));
    0
}

/// Makes the HELLO: the session id from the token, two fresh seeds, the handshake state; the seeds and the psk
/// are wiped on every path. False refused.
fn begin_handshake() -> bool {
    let w = &STATE.wcg;
    let mut x = [0u8; 32];
    let mut s = [0u8; 32];
    let mut sid = w.sid.get();
    let token = session_token().bytes().expect("secret");
    let sid_ok = unhex(&mut sid, token, SID_BYTES);
    w.sid.set(sid);
    let ok = sid_ok && read_random(&mut x) && read_random(&mut s) && {
        let mut hs = w.hs.get();
        let mut psk = w.psk.get();
        let relay_pk = w.relay_pk.get();
        let made = encode_hello(
            Some(&mut hs),
            Some(&sid),
            Some(&psk),
            Some(&relay_pk),
            own_slot(),
            clients(),
            window_k(),
            Some(&mut x),
            Some(&mut s),
            None,
        );
        w.hs.set(hs);
        wipe_copy(&mut hs);
        crypto::wipe(&mut psk);
        made
    };
    crypto::wipe(&mut x);
    crypto::wipe(&mut s);
    w.psk.set([0; 32]);
    ok
}

/// Sends the HELLO as it is (unsealed) to the relay.
fn send_hello() {
    let mut hs = STATE.wcg.hs.get();
    x4::net::send_bytes(relay_socket(), &hs.hello, HELLO_BYTES as i32);
    wipe_copy(&mut hs);
}

/// Sends `NGKEYREQ|1|<token>|<slot>` sealed (C's snprintf into char[96]): false when it does not fit.
fn send_key_request() -> bool {
    let mut request = [0u8; REQUEST_BYTES];
    let n = {
        let mut row = Row::begin(&mut request);
        row.append_text("NGKEYREQ|1|").append_ctext(session_token()).append_text("|").append_uint(own_slot());
        row.length()
    };
    if n <= 0 || n as usize >= REQUEST_BYTES {
        return false;
    }
    send_datagram(&request[..n as usize], n as usize);
    true
}

/// Takes the relay's WELCOME (C's wc_client_welcome on the handshake state and both streams): true established.
fn accept_welcome(welcome: &[u8]) -> bool {
    let w = &STATE.wcg;
    let mut hs = w.hs.get();
    let mut tx = w.tx.get();
    let mut rx = w.rx.get();
    let ok = decode_welcome(Some(&mut hs), Some(welcome), Some(&mut tx), Some(&mut rx));
    w.hs.set(hs);
    w.tx.set(tx);
    w.rx.set(rx);
    wipe_copy(&mut hs);
    ok
}
