//! Arming protocol 5 (UI thread, before the start; once started only the same values answer 1): the window
//! maximum after gate.wire(3, N), then optional forwarding. Peer links extend protocol 4 only.
use super::c_api::{
    peer_on, protocol5_on, set_protocol5_on, set_replay, set_window_k, started, wire_version,
};
use super::state::STATE;
use super::types::KMAX_MAX;

/// The environment switch of a journal replay (test only; the relay's --replay-journal).
const REPLAY_SWITCH: &core::ffi::CStr = c"X4LAN_REPLAY_INPUTS";

/// gate.adaptive_forward(on) (C's adapt_forward_configure): after gate.lookahead_adaptive, before the start.
pub fn arm_forward(on: bool) -> bool {
    if started() {
        return protocol5_on() && STATE.forward.get() == core::ffi::c_int::from(on);
    }
    if !protocol5_on() {
        return false;
    }
    STATE.forward.set(core::ffi::c_int::from(on));
    true
}

/// gate.lookahead_adaptive(kmax) (C's adapt_configure): protocol 5 with windows up to kmax (1..=KMAX_MAX).
pub fn arm(kmax: u32) -> bool {
    let valid = wire_version() == 3 && (1..=KMAX_MAX).contains(&kmax) && !peer_on(); // peer links extend protocol 4 only
    if started() {
        return valid && protocol5_on() && kmax == STATE.kmax.get();
    }
    if !valid {
        return false;
    }
    // Until the plan, the window maximum bounds every check that reads the window (pilot_delay_covers).
    set_protocol5_on();
    STATE.kmax.set(kmax);
    set_window_k(kmax);
    let mut replay = [0u8; 8];
    let on = x4::net::environment_variable(REPLAY_SWITCH, &mut replay) == 1 && replay[0] == b'1';
    set_replay(core::ffi::c_int::from(on));
    true
}
