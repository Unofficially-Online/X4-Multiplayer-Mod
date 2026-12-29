//! Protocol 5's sizes and stop reasons, and its four records: a schedule entry, a held permit, the forwarded copies
//! of one proposal tick and a tick run on copies.
use core::ffi::{c_char, c_int, c_uint};

use crate::core::net::wire::{BLOB_ROW_BYTES, CLIENTS_MAX, FORWARD_MAX, LOOKAHEAD_MAX};

/// Schedule entries kept, a ring by epoch-1 (ADAPT_ENTRIES).
pub const ENTRIES: u32 = 32;
/// The largest epoch a permit may name (ADAPT_EPOCH_MAX).
pub const EPOCH_MAX: u32 = 1_000_000;
/// The newest entries a tick near now can be governed by (ADAPT_LOOK).
pub const LOOK: u32 = 8;
/// Stop: a plan or entry this client cannot follow (ADAPT_STOP_PLAN).
pub const STOP_PLAN: u32 = 190;
/// Stop: not the proposal tick the schedule names (ADAPT_STOP_SOURCE).
pub const STOP_SOURCE: u32 = 191;
/// Stop: a proposal at a quiet tick (ADAPT_STOP_QUIET).
pub const STOP_QUIET: u32 = 192;
/// Stop: this client was dropped (ADAPT_STOP_DROPPED).
pub const STOP_DROPPED: u32 = 193;
/// Stop: a change the wire pilot records cannot follow (ADAPT_STOP_PILOT).
pub const STOP_PILOT: u32 = 194;
/// The largest pilot delay an entry may carry, = PILOT_DELAY_MAX (ADAPT_PILOT_MAX).
pub const PILOT_MAX: u32 = 30;
/// Largest protocol 5 adaptive lookahead kmax accepted at arming (ADAPT_KMAX_MAX; lag up to KMAX_MAX + 1).
pub const KMAX_MAX: u32 = 24;
/// Stop: a tick run on forwarded copies whose permit names other inputs (ADAPT_STOP_FORWARD).
pub const STOP_FORWARD: u32 = 114;
/// Stop: two different forwarded copies of one proposal (ADAPT_STOP_FORWARD_TWICE).
pub const STOP_FORWARD_TWICE: u32 = 115;
/// Forwarded copies kept, a ring by proposal tick (ADAPT_FWD_RING).
pub const FWD_RING: u32 = 64;
/// The permit, run and confirmation rings: lookahead's ring of k+1+m (LOOKAHEAD_RING).
pub const RING: usize = FORWARD_MAX as usize + 1;
/// Clients a permit carries at most (GATE_CLIENTS_MAX).
pub const CLIENTS: usize = CLIENTS_MAX as usize;
/// The forwarding window W before the relay grants a wider one (GATE_LOOKAHEAD_MAX).
pub const FWD_TOP_FIRST: u32 = LOOKAHEAD_MAX;
/// The widest forwarding window this client's rings hold (GATE_FORWARD_MAX).
pub const FWD_TOP_MAX: u32 = FORWARD_MAX;
/// The datagrams one drain reads at most: four rings' worth.
pub const DRAIN_MAX: usize = 4 * RING;
/// Bytes of a head buffer (`<kind>|5|<token>|<slot>|`): a longer head is refused.
pub const HEAD_BYTES: usize = 64;
/// Bytes of the permit's canonical prefix buffer: a longer prefix is ignored.
pub const PREFIX_BYTES: usize = 224;
/// Bytes of a hello datagram's buffer.
pub const HELLO_BYTES: usize = 96;
/// Bytes of the permit's text one part carries (the last one what is left); the relay cuts there too.
pub const PART_TEXT: usize = 1024;
/// Bytes of the largest permit in parts (ADAPT_PARTS_MAX = 4 parts); eight full blobs have 3,938.
pub const PARTS_BYTES: usize = 4 * PART_TEXT;
/// Permits in parts kept, a ring by tick wider than every window (ADAPT_PARTS_RING).
pub const PARTS_RING: u32 = 64;
/// Older reports a new one takes along at most, while the relay sees this line lose packets (NGCARRY; ADAPT_CARRY_MAX).
pub const CARRY_MAX: u32 = 3;
/// Older reports a new one takes along on a line that loses nothing (LOOKAHEAD_REDUNDANT).
pub const CARRY_FIRST: u32 = 1;
/// Bytes of a pong datagram's buffer.
pub const PONG_BYTES: usize = 128;
/// The largest hold a pong reports, in microseconds.
pub const PONG_HELD_MAX_US: u64 = 1_000_000_000;
/// A report not sent for this long is sent again while waiting (LOOKAHEAD_RESEND_MS).
pub const RESEND_MS: u64 = 100;

/// Stop: the relay stopped this client (NGSTOP; a wait result).
pub const STOP_RELAY: u32 = 1;
/// Stop: X4's game time moved while the gate waited.
pub const STOP_CLOCK_DRIFT: u32 = 5;
/// Stop: the game window was closed.
pub const STOP_WINDOW_CLOSED: u32 = 6;
/// Stop: no permit within the session's time-out.
pub const STOP_TIMEOUT: u32 = 7;
/// Stop: a socket error other than a time-out.
pub const STOP_SOCKET: u32 = 8;
/// Stop: this client's own proposal changed or could not be sealed.
pub const STOP_OWN_PROPOSAL: u32 = 56;

/// One entry of the schedule: from proposal tick `start` on, lag `lag` and pilot delay `pilot` (C's adapt_entry).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The first proposal tick it governs.
    pub start: u64,
    /// The input lag L (the window k = L-1).
    pub lag: c_uint,
    /// The pilot delay.
    pub pilot: c_uint,
}

impl Entry {
    /// An empty slot (C's memset to 0).
    pub const EMPTY: Entry = Entry { start: 0, lag: 0, pilot: 0 };
}

/// One permit held for a tick not run yet (C's adapt_permit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Permit {
    /// The tick it permits.
    pub tick: u64,
    /// The proposal tick it carries (0 for a gap permit).
    pub source: u64,
    /// 1 while the slot holds a permit.
    pub used: c_int,
    /// 1 for a gap permit (no inputs).
    pub gap: c_int,
    /// The epoch it named.
    pub epoch: c_uint,
    /// The slots the relay dropped (bit i = slot i+1).
    pub mask: c_uint,
    /// The schedule entry of that epoch it carried.
    pub entry: Entry,
    /// Each client's proposal (hex, 0-terminated).
    pub blobs: [[c_char; BLOB_ROW_BYTES]; CLIENTS],
}

impl Permit {
    /// An empty slot (C's memset to 0).
    pub const EMPTY: Permit = Permit {
        tick: 0,
        source: 0,
        used: 0,
        gap: 0,
        epoch: 0,
        mask: 0,
        entry: Entry::EMPTY,
        blobs: [[0; BLOB_ROW_BYTES]; CLIENTS],
    };
}

/// One permit still coming in parts (C's adapt_parts_row).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Parts {
    /// The tick it is for (0: a free slot).
    pub tick: u64,
    /// Bytes of the whole permit.
    pub total: c_uint,
    /// The CRC-32 of the whole permit.
    pub check: c_uint,
    /// Bit i: part i is here.
    pub have: c_uint,
    /// The permit's text, as far as it is here.
    pub text: [u8; PARTS_BYTES],
}

impl Parts {
    /// A free slot (C's memset to 0).
    pub const EMPTY: Parts = Parts { tick: 0, total: 0, check: 0, have: 0, text: [0; PARTS_BYTES] };
}

/// The forwarded copies of one proposal tick (C's adapt_fwd).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Copies {
    /// The proposal tick.
    pub source: u64,
    /// Bit i: slot i+1's copy is held.
    pub have: c_uint,
    /// 1 while the slot holds copies of `source`.
    pub used: c_uint,
    /// Each client's copy (hex, 0-terminated).
    pub blobs: [[c_char; BLOB_ROW_BYTES]; CLIENTS],
}

impl Copies {
    /// An empty slot (C's memset to 0).
    pub const EMPTY: Copies = Copies { source: 0, have: 0, used: 0, blobs: [[0; BLOB_ROW_BYTES]; CLIENTS] };
}

/// A tick run on forwarded copies, kept until its permit confirms it (C's adapt_run).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Run {
    /// The tick run.
    pub tick: u64,
    /// The proposal tick its inputs came from (a gap: the cursor, the next one a permit carries).
    pub source: u64,
    /// 1 while the slot waits for its permit.
    pub used: c_uint,
    /// The drop mask it ran with.
    pub mask: c_uint,
    /// 1 when it ran as a gap of the schedule.
    pub gap: c_int,
    /// The inputs it ran with (hex, 0-terminated).
    pub blobs: [[c_char; BLOB_ROW_BYTES]; CLIENTS],
    /// C's tail padding (zeroed with the record).
    pub pad: [u8; 4],
}

impl Run {
    /// An empty slot (C's memset to 0).
    pub const EMPTY: Run = Run {
        tick: 0,
        source: 0,
        used: 0,
        mask: 0,
        gap: 0,
        blobs: [[0; BLOB_ROW_BYTES]; CLIENTS],
        pad: [0; 4],
    };
}

/// tick_rate's newest step-rate entry of a permit (C's trate_entry; filled and read by core/tick_rate.h).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RateEntry {
    /// The entry's epoch (0: the permit carried none).
    pub epoch: u64,
    /// The first tick it applies to.
    pub start: u64,
    /// The step rate in steps per second.
    pub hz: u32,
}
