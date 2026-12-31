//! A line that dies in one direction (players' games of 26 and 28 Dec 2026, three over Cloudflare): this client waits
//! for a permit, the relay sends it and pings, and nothing arrives, though this client's own words still get there: a
//! router or a relay service on the way lost the way back to this port. After DEAF_MS without a ping the client speaks
//! from a new port. The relay follows a player to another port of the same address when his reports carry on and a ping
//! came back from there (native_gate_adaptive.py, move). The old port stays open and is listened to, and the two take
//! turns at speaking, so a line that comes back by itself is taken as before. The second port lives inside one wait
//! only; the wait's row LINE_PORT says how it went. Nothing simulated reads any of it.
use x4::net::{self, INVALID_SOCKET, Socket};

use super::c_api::{line_open, line_swap, sends_settled};
use super::state::STATE;
use crate::diagnostics::crash_note::note_aside;

/// Nothing heard for this long, milliseconds: the relay pings a waiting player several times a second.
const DEAF_MS: u64 = 3000;
/// One port's turn: the relay follows after a second of silence on the old port (MOVE_SILENT_S) and a round trip.
const TURN_MS: u64 = 2500;
/// Bytes of the row's buffer.
const ROW_BYTES: usize = 192;

/// What to do with the two ports now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// Nothing.
    Stay,
    /// Speak from a new port; the one that spoke rests.
    Renew,
    /// The resting port speaks again.
    Change,
    /// Something came to the resting port: it speaks again, the other one is closed.
    TakeResting,
    /// The port that speaks was heard: the resting one is closed.
    Settle,
}

/// The two ports of one wait.
pub struct Ports {
    /// The port that rests: listened to, not spoken from (INVALID_SOCKET: none).
    resting: Socket,
    /// The port that speaks was opened in this wait.
    is_new: bool,
    /// tick_count_ms when the port that speaks took its turn (0: no turn yet).
    turn_ms: u64,
    /// Ports opened in this wait.
    opened: u32,
    /// How long nothing had been heard at the longest, milliseconds.
    deaf_ms: u64,
    /// Which port was heard first behind the silence.
    heard_by: &'static str,
}

/// The next step: `heard_ms` is when the newest ping came (the wait's beginning before one), `is_word` that a datagram
/// waits at the resting port. A relay that never pinged this client is no line that died.
fn next(ports: &Ports, is_pinged: bool, heard_ms: u64, now_ms: u64, is_word: bool) -> Act {
    let has_resting = ports.resting != INVALID_SOCKET;
    if has_resting && is_word {
        return Act::TakeResting;
    }
    if has_resting && heard_ms > ports.turn_ms {
        return Act::Settle;
    }
    let is_deaf = is_pinged && now_ms.wrapping_sub(heard_ms) >= DEAF_MS;
    if !is_deaf || (ports.turn_ms != 0 && now_ms.wrapping_sub(ports.turn_ms) < TURN_MS) {
        return Act::Stay;
    }
    if ports.is_new { Act::Change } else { Act::Renew }
}

impl Ports {
    /// A wait begins: one port.
    pub fn one() -> Ports {
        Ports { resting: INVALID_SOCKET, is_new: false, turn_ms: 0, opened: 0, deaf_ms: 0, heard_by: "none" }
    }

    /// Closes the port that rests, once no lane sends by it still (core/net/bulk_lane.h).
    fn close_resting(&mut self) {
        let socket = core::mem::replace(&mut self.resting, INVALID_SOCKET);
        if socket != INVALID_SOCKET {
            sends_settled();
            net::close(socket);
        }
    }

    /// `socket` speaks from now on and the one that spoke rests. False when the session's end took that one meanwhile:
    /// then nothing speaks any more.
    fn speak_by(&mut self, socket: Socket) -> bool {
        let spoke = line_swap(socket);
        if spoke == INVALID_SOCKET {
            net::close(line_swap(INVALID_SOCKET));
            return false;
        }
        self.resting = spoke;
        true
    }

    /// One look, in every turn of the wait. `heard_ms`: when the newest ping came.
    pub fn look(&mut self, is_pinged: bool, heard_ms: u64, now_ms: u64) {
        let mut queued = 0;
        let is_word =
            self.resting != INVALID_SOCKET && net::bytes_queued(self.resting, &mut queued) == 0 && queued > 0;
        let act = next(self, is_pinged, heard_ms, now_ms, is_word);
        if act != Act::Stay && act != Act::Settle {
            self.deaf_ms = self.deaf_ms.max(now_ms.wrapping_sub(heard_ms));
        }
        match act {
            Act::Stay => {}
            Act::Renew => {
                self.turn_ms = now_ms; // a port that cannot be opened is tried again a turn later
                let socket = line_open();
                if socket != INVALID_SOCKET {
                    self.close_resting();
                    if self.speak_by(socket) {
                        self.is_new = true;
                        self.opened += 1;
                        STATE.ports_opened.bump();
                    }
                }
            }
            Act::Change | Act::TakeResting => {
                self.turn_ms = now_ms;
                let socket = core::mem::replace(&mut self.resting, INVALID_SOCKET);
                if self.speak_by(socket) {
                    self.is_new = !self.is_new;
                }
                if act == Act::TakeResting {
                    self.heard(now_ms);
                }
            }
            Act::Settle => self.heard(now_ms),
        }
    }

    /// The port that speaks was heard: the other one goes. A later silence in the same wait begins anew.
    fn heard(&mut self, now_ms: u64) {
        self.heard_by = if self.is_new { "new" } else { "old" };
        self.close_resting();
        self.is_new = false; // it is the player's port now
        self.turn_ms = now_ms;
    }

    /// The wait is over (`stop`: its stop reason, 0 the permit came): one port is left, and a wait with a new one has
    /// its row.
    pub fn end(mut self, tick: u64, stop: u32) {
        if self.resting != INVALID_SOCKET && stop == 0 {
            self.heard_by = if self.is_new { "new" } else { "old" };
        }
        self.close_resting();
        if self.opened == 0 {
            return;
        }
        if self.heard_by == "new" {
            STATE.ports_kept.bump();
        }
        let mut line = [0u8; ROW_BYTES];
        let mut row = x4::Row::begin(&mut line);
        row.append_text("[X4LAN] NATIVE_GATE LINE_PORT tick=").append_u64(tick);
        row.append_text(" deaf_ms=").append_u64(self.deaf_ms);
        row.append_text(" opened=").append_uint(self.opened);
        row.append_text(" heard_by=").append_text(self.heard_by);
        row.append_text(" stop=").append_uint(stop).append_text("\r\n");
        let length = usize::try_from(row.length()).unwrap_or(0).min(ROW_BYTES);
        note_aside::write(&line[..length]);
    }
}

/// Ports in a state of a wait, for the tests.
#[cfg(test)]
fn ports(resting: Socket, is_new: bool, turn_ms: u64) -> Ports {
    Ports { resting, is_new, turn_ms, ..Ports::one() }
}

/// Checks that a line that is heard, and a relay that never pinged, change nothing.
#[test]
fn a_line_that_is_heard_keeps_its_port() {
    assert_eq!(next(&Ports::one(), true, 10_000, 12_999, false), Act::Stay);
    assert_eq!(next(&Ports::one(), false, 10_000, 60_000, false), Act::Stay);
}

/// Checks the turns of a deaf line: a new port after DEAF_MS, the old one a turn later, then another new one.
#[test]
fn the_ports_take_turns_while_nothing_is_heard() {
    assert_eq!(next(&Ports::one(), true, 10_000, 13_000, false), Act::Renew);
    assert_eq!(next(&ports(7, true, 13_000), true, 10_000, 15_499, false), Act::Stay);
    assert_eq!(next(&ports(7, true, 13_000), true, 10_000, 15_500, false), Act::Change);
    assert_eq!(next(&ports(8, false, 15_500), true, 10_000, 17_999, false), Act::Stay);
    assert_eq!(next(&ports(8, false, 15_500), true, 10_000, 18_000, false), Act::Renew);
}

/// Checks that whichever port is heard first stays: a word at the resting one, or a ping behind the turn's begin.
#[test]
fn the_port_that_is_heard_stays() {
    assert_eq!(next(&ports(7, true, 13_000), true, 10_000, 13_100, true), Act::TakeResting);
    assert_eq!(next(&ports(8, false, 15_500), true, 10_000, 15_600, true), Act::TakeResting);
    assert_eq!(next(&ports(7, true, 13_000), true, 14_300, 14_300, false), Act::Settle);
    assert_eq!(next(&ports(7, true, 13_000), true, 13_000, 13_100, false), Act::Stay);
}

/// Checks that a second silence in the same wait begins with a new port again, a turn after the last one at the soonest.
#[test]
fn a_second_silence_begins_anew() {
    let settled = ports(INVALID_SOCKET, false, 14_300);
    assert_eq!(next(&settled, true, 20_000, 22_999, false), Act::Stay);
    assert_eq!(next(&settled, true, 20_000, 23_000, false), Act::Renew);
}
