//! What protocol 5 keeps. The main thread (the gate's frame) writes and reads everything; adapt_reset and the
//! configuration run on the UI thread before the start, the status and Lua reads there without a lock (as C).
//! The variables C neighbours declare before this module (wire_adaptive, adapt_source, adapt_source_set,
//! adapt_ready, adapt_replay) stay C's (adaptive/c_shared.h) and are reached through c_api.rs.
use core::ffi::{c_char, c_int, c_uint};

use x4::net::{INVALID_SOCKET, SocketAddress};
use x4::{CText, Cell};

use crate::core::net::wire::BLOB_ROW_BYTES;

use super::paths_punch::CANDIDATES;
use super::types::{CLIENTS, Copies, ENTRIES, Entry, FWD_RING, FWD_TOP_FIRST, Permit, RING, Run};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The schedule: entry of epoch e+1 in slot e % ENTRIES (adopt; read everywhere, the Lua plan too).
    pub entries: Cell<[Entry; ENTRIES as usize]>,
    /// The permits held for ticks not run yet, slot tick % RING (receive_permit, take).
    pub permits: Cell<[Permit; RING]>,
    /// The blobs of the permit being parsed (wire's gate_permit_blobs writes them; receive_permit).
    pub scratch: Cell<[[c_char; BLOB_ROW_BYTES]; CLIENTS]>,
    /// Forwarded copies by proposal tick, slot source % FWD_RING (receive_copy, take).
    pub copies: Cell<[Copies; FWD_RING as usize]>,
    /// Ticks run on copies, waiting for their permits, slot tick % RING (take, receive_permit).
    pub runs: Cell<[Run; RING]>,
    /// tick+1 of a confirmed tick, slot tick % RING (0 = none; confirm).
    pub confirmed: Cell<[u64; RING]>,
    /// The largest window this client follows, 1..8 (configure, UI thread before the start).
    pub kmax: Cell<c_uint>,
    /// Schedule entries held (adopt).
    pub epoch: Cell<c_uint>,
    /// The slots the relay dropped so far, bit i = slot i+1 (take).
    pub dropped_mask: Cell<c_uint>,
    /// 1 once an entry changed the pilot delay with the lag (adopt).
    pub follows: Cell<c_int>,
    /// The next non-quiet proposal tick a permit must carry (take).
    pub cursor: Cell<u64>,
    /// The performance counter when the relay socket was last found empty (drain, wait, reset).
    pub empty_qpc: Cell<i64>,
    /// 1 when the client runs on forwarded copies (gate.adaptive_forward, UI thread before the start).
    pub forward: Cell<c_int>,
    /// W = k+m, the forwarding window: 8, or what the relay grants (NGFWDW, at most 16).
    pub forward_top: Cell<c_uint>,
    /// F, the newest tick whose permit was taken or matched with all before it (confirm).
    pub final_tick: Cell<u64>,
    /// Ticks run on copies (take).
    pub copy_runs: Cell<u64>,
    /// Ticks run on copies whose permit matched (receive_permit).
    pub copies_checked: Cell<u64>,
    /// Copies kept (receive_copy).
    pub copies_received: Cell<u64>,
    /// Identical copies received again (receive_copy).
    pub copy_duplicates: Cell<u64>,
    /// Copies outside the ring's window (receive_copy).
    pub copies_stale: Cell<u64>,
    /// Forwarding hellos sent (send_hellos).
    pub hellos: Cell<u64>,
    /// Hellos sent that say this client joins permits in parts (send_parts_hello).
    pub parts_hellos: Cell<u64>,
    /// Parts of permits kept (receive_part).
    pub parts_received: Cell<u64>,
    /// Permits joined from their parts (receive_part).
    pub parts_joined: Cell<u64>,
    /// Reports sent again for a lost permit while this client ran on (ask_lost).
    pub lost_asked: Cell<u64>,
    /// How often a tick waited so that the report of F-k stays in the ring (in_ring).
    pub ring_waits: Cell<u64>,
    /// Pings answered (read_datagram).
    pub pings: Cell<u64>,
    /// Gap permits taken (take).
    pub gaps: Cell<u64>,
    /// Waits that found nothing (wait).
    pub idle: Cell<u64>,
    /// Reports sent again (resend_overdue).
    pub resends: Cell<u64>,
    /// Permits for ticks already run (receive_permit).
    pub stale: Cell<u64>,
    /// Identical copies of held permits (receive_permit).
    pub duplicates: Cell<u64>,
    /// The farthest a held permit was ahead of the completed tick, in ticks (receive_permit).
    pub ahead_max_ticks: Cell<u64>,
    /// Why the last refusal happened ("none" until one; every refusal).
    pub why: Cell<CText>,
    /// Numeric WSAGetLastError()/errno of the fatal STOP_SOCKET recv error (-1 until one).
    pub recv_err: Cell<c_int>,
    /// Consecutive recoverable UDP recv errors without a received datagram (bounded by RECV_TRANSIENT_LIMIT).
    pub recv_err_streak: Cell<c_uint>,
    /// Journal replay: permits whose own slot differed from the sealed proposal (receive_permit).
    pub replay_own: Cell<u64>,
    /// 1 when proposals also go direct to the other players (gate.adaptive_forward(2), UI thread before the start).
    pub p2p: Cell<c_int>,
    /// Ports opened because nothing was heard any more, and waits in which the new one was heard (ports_renew.rs).
    pub ports_opened: Cell<u64>,
    /// The second of the two.
    pub ports_kept: Cell<u64>,
    /// The P2P socket (paths_punch.rs): INVALID_SOCKET until its first use.
    pub p2p_socket: Cell<usize>,
    /// 1 once the P2P socket could not be opened: no direct paths in this X4 (everything relayed).
    pub p2p_failed: Cell<c_int>,
    /// 1 once the relay named the candidates (NGP2PADDR): the hellos stop, the probes start.
    pub p2p_told: Cell<c_int>,
    /// Each slot's candidates from the relay, slot i+1 in row i (SocketAddress::ZERO: none).
    pub p2p_candidates: Cell<[[SocketAddress; CANDIDATES]; CLIENTS]>,
    /// The address each slot's probe or answer came from, where its copies go (ZERO: none yet).
    pub p2p_routes: Cell<[SocketAddress; CLIENTS]>,
    /// tick_count_ms of each slot's newest answer (0: none): direct while younger than paths_punch::QUIET_MS.
    pub p2p_answered_ms: Cell<[u64; CLIENTS]>,
    /// The nonce of the newest probe to each slot (0: none open).
    pub p2p_nonces: Cell<[u64; CLIENTS]>,
    /// The performance counter when the newest probe to each slot left.
    pub p2p_probe_qpc: Cell<[i64; CLIENTS]>,
    /// Each slot's newest round trip not yet reported to the relay, microseconds (0: none).
    pub p2p_rtt_us: Cell<[u64; CLIENTS]>,
    /// How long that round trip's answer may have waited unread at both ends, microseconds.
    pub p2p_held_us: Cell<[u64; CLIENTS]>,
    /// The newest probe nonce used.
    pub p2p_nonce: Cell<u64>,
    /// The performance counter when the P2P socket was last found empty (an answer's hold).
    pub p2p_empty_qpc: Cell<i64>,
    /// tick_count_ms when the next hello is due.
    pub p2p_next_hello_ms: Cell<u64>,
    /// tick_count_ms when the next probe round is due.
    pub p2p_next_probe_ms: Cell<u64>,
    /// tick_count_ms when the next round-trip report is due.
    pub p2p_next_report_ms: Cell<u64>,
    /// Bit i: the held copy of slot i+1 in that copies slot came direct (slot source % FWD_RING, as `copies`).
    pub p2p_direct_bits: Cell<[c_uint; FWD_RING as usize]>,
    /// Copies whose first copy came direct.
    pub p2p_direct_first: Cell<u64>,
    /// Copies whose first copy came from the relay.
    pub p2p_relay_first: Cell<u64>,
    /// Copies of one proposal that differed between the paths (the relay's kept; never a stop).
    pub p2p_mismatched: Cell<u64>,
    /// P2P datagrams refused: another token or slot, an address the relay did not name, malformed.
    pub p2p_refused: Cell<u64>,
    /// Direct copies sent.
    pub p2p_sent: Cell<u64>,
}

/// The one state.
pub static STATE: State = State {
    entries: Cell::new([Entry::EMPTY; ENTRIES as usize]),
    permits: Cell::new([Permit::EMPTY; RING]),
    scratch: Cell::new([[0; BLOB_ROW_BYTES]; CLIENTS]),
    copies: Cell::new([Copies::EMPTY; FWD_RING as usize]),
    runs: Cell::new([Run::EMPTY; RING]),
    confirmed: Cell::new([0; RING]),
    kmax: Cell::new(0),
    epoch: Cell::new(0),
    dropped_mask: Cell::new(0),
    follows: Cell::new(0),
    cursor: Cell::new(0),
    empty_qpc: Cell::new(0),
    forward: Cell::new(0),
    forward_top: Cell::new(FWD_TOP_FIRST),
    final_tick: Cell::new(0),
    copy_runs: Cell::new(0),
    copies_checked: Cell::new(0),
    copies_received: Cell::new(0),
    copy_duplicates: Cell::new(0),
    copies_stale: Cell::new(0),
    hellos: Cell::new(0),
    parts_hellos: Cell::new(0),
    parts_received: Cell::new(0),
    parts_joined: Cell::new(0),
    lost_asked: Cell::new(0),
    ring_waits: Cell::new(0),
    pings: Cell::new(0),
    gaps: Cell::new(0),
    idle: Cell::new(0),
    resends: Cell::new(0),
    stale: Cell::new(0),
    duplicates: Cell::new(0),
    ahead_max_ticks: Cell::new(0),
    why: Cell::new(CText::of(c"none")),
    recv_err: Cell::new(-1),
    recv_err_streak: Cell::new(0),
    replay_own: Cell::new(0),
    p2p: Cell::new(0),
    ports_opened: Cell::new(0),
    ports_kept: Cell::new(0),
    p2p_socket: Cell::new(INVALID_SOCKET),
    p2p_failed: Cell::new(0),
    p2p_told: Cell::new(0),
    p2p_candidates: Cell::new([[SocketAddress::ZERO; CANDIDATES]; CLIENTS]),
    p2p_routes: Cell::new([SocketAddress::ZERO; CLIENTS]),
    p2p_answered_ms: Cell::new([0; CLIENTS]),
    p2p_nonces: Cell::new([0; CLIENTS]),
    p2p_probe_qpc: Cell::new([0; CLIENTS]),
    p2p_rtt_us: Cell::new([0; CLIENTS]),
    p2p_held_us: Cell::new([0; CLIENTS]),
    p2p_nonce: Cell::new(0),
    p2p_empty_qpc: Cell::new(0),
    p2p_next_hello_ms: Cell::new(0),
    p2p_next_probe_ms: Cell::new(0),
    p2p_next_report_ms: Cell::new(0),
    p2p_direct_bits: Cell::new([0; FWD_RING as usize]),
    p2p_direct_first: Cell::new(0),
    p2p_relay_first: Cell::new(0),
    p2p_mismatched: Cell::new(0),
    p2p_refused: Cell::new(0),
    p2p_sent: Cell::new(0),
};
