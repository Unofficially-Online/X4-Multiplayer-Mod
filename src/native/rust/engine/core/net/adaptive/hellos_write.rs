//! The hellos beside the tick 0 report: NGEARLY and NGDELAY when the pilot delay may be the lag
//! (players/input/pilot_early.h), and with forwarding NGFWDON|...|1 then the widest window this client can run.
//! A forwarding relay plans from the pairs only when every client said so.
//! And NGPARTON: this client joins permits in parts (parts_join.rs).
use super::c_api::{pilot_early, wire_send};
use super::heads_encode::encode_line;
use super::state::STATE;
use super::types::{FWD_TOP_MAX, HELLO_BYTES};

/// NGPARTON|5|<token>|<slot>|1 (C's adapt_parts_hello): the relay may send this client a large permit in
/// parts (parts_join.rs). With the first report and with every resend: a relay that did not hear it sends a
/// large permit whole, a path that loses it makes this client send its report again, and this comes along.
pub fn send_parts_hello() {
    let mut hello = [0u8; HELLO_BYTES];
    if let Some(n) = encode_line("NGPARTON", 1, &mut hello) {
        wire_send(&hello[..n]);
        STATE.parts_hellos.bump();
    }
}

/// Sends the hellos (C's adapt_fwd_hello), each only when its text fits the 96-byte buffer.
pub fn send_hellos() {
    let mut hello = [0u8; HELLO_BYTES];
    if pilot_early() {
        // a plan whose pilot delay is the lag is fine here
        if let Some(n) = encode_line("NGEARLY", 1, &mut hello) {
            wire_send(&hello[..n]);
        }
        if let Some(n) = encode_line("NGDELAY", 1, &mut hello) {
            wire_send(&hello[..n]); // and one that follows the step rate
        }
    }
    if STATE.forward.get() == 0 {
        return;
    }
    if let Some(n) = encode_line("NGFWDON", 1, &mut hello) {
        wire_send(&hello[..n]);
        STATE.hellos.bump();
    }
    if let Some(n) = encode_line("NGFWDON", FWD_TOP_MAX, &mut hello) {
        wire_send(&hello[..n]); // the widest window this client can run
    }
}
