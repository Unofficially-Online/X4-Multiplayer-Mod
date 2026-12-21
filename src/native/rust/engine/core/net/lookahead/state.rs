//! What the lookahead window keeps. The main thread (the gate's frame) writes and reads everything; lookahead_reset
//! runs on the UI thread at the gate start, before the frames (as C).
use core::ffi::c_char;

use x4::Cell;

use crate::core::net::wire::BLOB_ROW_BYTES;

use super::types::{CLIENTS, Permit, REDUNDANT, RING, Report};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The sealed reports of ticks completed-k..completed, slot tick % RING (seal, send; adaptive.h reads them).
    pub reports: Cell<[Report; RING]>,
    /// The permits held for ticks completed+1..completed+1+k, slot tick % RING (receive_permit, take; the
    /// render frames read them).
    pub permits: Cell<[Permit; RING]>,
    /// The blobs of the permit being parsed (wire's gate_permit_blobs writes them; receive_permit).
    pub scratch: Cell<[[c_char; BLOB_ROW_BYTES]; CLIENTS]>,
    /// Permits taken without waiting (wait; the render frames read it).
    pub ready: Cell<u64>,
    /// The farthest a held permit was ahead of the completed tick, in ticks (receive_permit).
    pub ahead_max_ticks: Cell<u64>,
    /// Waits that found nothing (wait).
    pub idle: Cell<u64>,
    /// Reports sent again after RESEND_MS (resend_overdue).
    pub resends: Cell<u64>,
    /// Permits for ticks already run (receive_permit).
    pub stale: Cell<u64>,
    /// Identical copies of held permits (receive_permit).
    pub duplicates: Cell<u64>,
    /// The drop mask of the permits taken so far (take, reset).
    pub dropped_mask: Cell<u32>,
    /// Older reports a new report takes along (C's lookahead_redundant; the tests of exact datagram counts set 0).
    pub redundant: Cell<u32>,
    /// Copies of older reports sent along with new ones (send_new; never reset, as C).
    pub copies: Cell<u64>,
    /// Consecutive recoverable UDP recv errors without a received datagram (bounded by RECV_TRANSIENT_LIMIT).
    pub recv_err_streak: Cell<u32>,
}

/// The one state.
pub static STATE: State = State {
    reports: Cell::new([Report::EMPTY; RING]),
    permits: Cell::new([Permit::EMPTY; RING]),
    scratch: Cell::new([[0; BLOB_ROW_BYTES]; CLIENTS]),
    ready: Cell::new(0),
    ahead_max_ticks: Cell::new(0),
    idle: Cell::new(0),
    resends: Cell::new(0),
    stale: Cell::new(0),
    duplicates: Cell::new(0),
    dropped_mask: Cell::new(0),
    redundant: Cell::new(REDUNDANT),
    copies: Cell::new(0),
    recv_err_streak: Cell::new(0),
};
