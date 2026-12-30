//! What the UI build family keeps (C's ui_build/state.h). Owners: the UI thread at arming (armed, factions, the
//! claim tables, the faction IDs, X4's functions); the UI thread at the capture writes the open batch, the
//! predicted tokens and the refusals' ring, the probe's frame (the same thread) flushes it; the apply in the probe's
//! frame writes the received batches, the arena and the frame's receipt. The counters are interlocked (C's
//! volatile LONG64) because the status may read them from elsewhere. ui_construct and the tests reach every field
//! under its C name.
use core::ffi::{c_char, c_int, c_uint};
use core::sync::atomic::AtomicI64;

use x4::{CText, Cell};

use super::c_api::{ClaimRef, NO_CLAIM};
use super::sale_quote::Quote;
use super::types::{
    ARENA_BYTES, Arena, BATCH_CAP, BATCH_MAX, CLAIMS, FACTION_ID_BYTES, Fns, GUARD_MAX, HIDDEN_BYTES, Hidden,
    RECORDS_CAP, RING, Refusal, Rx, SLOTS, STRINGS_CAP,
};

/// Slot k's own call scope (test seam; None: mission_owners' mpp_call_enter / mpp_call_leave).
pub type OwnScopeFn = extern "C" fn(c_uint) -> c_int;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The reader's arena (the applied records' stock structs).
    pub arena: Arena,
    /// The hidden struct a call returns by pointer (the decode's 'h'; C's function-local static).
    pub hidden: Hidden,
    /// 1 once armed.
    pub armed: Cell<c_int>,
    /// 1 in factions mode.
    pub factions: Cell<c_int>,
    /// Why arming refused ("-" when armed or never tried).
    pub arm_why: Cell<CText>,
    /// The guard table's index of each claim.
    pub guard_of: Cell<[u16; CLAIMS]>,
    /// Each guard entry's claim (C's `const uibuild_claim *`), NULL when not this family's.
    pub claim_at: Cell<[ClaimRef; GUARD_MAX]>,
    /// Slot k's faction ID (the identity plan's; ReserveBuildPlot names its faction by ID).
    pub faction_id: Cell<[[c_char; FACTION_ID_BYTES]; SLOTS]>,
    /// X4's functions (tests: stand-ins).
    pub fns: Cell<Fns>,
    /// The refusals not yet drained.
    pub ring: Cell<[Refusal; RING]>,
    /// The ring's next write.
    pub ring_head: Cell<c_uint>,
    /// The ring's next read.
    pub ring_tail: Cell<c_uint>,
    /// Claimed calls and Lua records taken into a batch.
    pub captured: AtomicI64,
    /// Refusals.
    pub refused: AtomicI64,
    /// Batches sent.
    pub batches_out: AtomicI64,
    /// Parts sent.
    pub parts_out: AtomicI64,
    /// Batches dropped before they went out.
    pub dropped: AtomicI64,
    /// Parts received.
    pub parts_in: AtomicI64,
    /// Batches torn on receipt.
    pub torn: AtomicI64,
    /// Batches received whole.
    pub batches_in: AtomicI64,
    /// Records run.
    pub records_ran: AtomicI64,
    /// Records skipped.
    pub records_skipped: AtomicI64,
    /// Lua records run by the Lua core.
    pub lua_records: AtomicI64,
    /// Check-only calls at the capture.
    pub checks: AtomicI64,
    /// Plan commits captured (ui_construct's counts live here).
    pub plan_captured: AtomicI64,
    /// Plan commits refused.
    pub plan_refused: AtomicI64,
    /// Plan commits run.
    pub plan_ran: AtomicI64,
    /// Plan commits X4 kept a task for.
    pub plan_valid: AtomicI64,
    /// Plan commits skipped.
    pub plan_skipped: AtomicI64,
    /// Construction IDs put back.
    pub plan_ids_rewound: AtomicI64,
    /// Times the construction ID counter was put back.
    pub plan_ids_rewinds: AtomicI64,
    /// Why the last plan commit was refused.
    pub plan_last_why: Cell<CText>,
    /// Slot k's own scopes entered for inventory claims.
    pub own_scopes: AtomicI64,
    /// The open batch's records.
    pub open: Cell<[u8; BATCH_CAP]>,
    /// The open batch's bytes.
    pub open_length: Cell<c_uint>,
    /// The open batch's record count.
    pub open_records: Cell<c_uint>,
    /// The local confirmation's yard and selected ships, only while capturing a sale.
    pub(super) open_sale: Cell<Quote>,
    /// The open batch's string literals.
    pub open_strings: Cell<c_uint>,
    /// Each open record's claim: 1 + claim index, 0 a Lua record.
    pub open_claim: Cell<[u8; RECORDS_CAP]>,
    /// Each literal's place in the pool.
    pub open_string_at: Cell<[c_uint; STRINGS_CAP]>,
    /// The open batch's literals.
    pub open_pool: Cell<[c_char; BATCH_CAP]>,
    /// The pool's bytes used.
    pub open_pool_length: Cell<c_uint>,
    /// The open batch's sequence.
    pub seq: Cell<u8>,
    /// 1 while the open batch goes out.
    pub flushing: Cell<c_int>,
    /// The record being written.
    pub record_buffer: Cell<[u8; BATCH_CAP]>,
    /// The record being written's string pool.
    pub record_pool: Cell<[c_char; BATCH_CAP]>,
    /// The predicted build task tokens of the open records.
    pub tokens: Cell<[u64; RECORDS_CAP]>,
    /// Test seam: slot k's own scope entered.
    pub own_enter: Cell<Option<OwnScopeFn>>,
    /// Test seam: slot k's own scope left.
    pub own_leave: Cell<Option<OwnScopeFn>>,
    /// Each slot's received batch.
    pub rx: Cell<[Rx; SLOTS]>,
    /// The frame's tick.
    pub frame_tick: Cell<u64>,
    /// Hulls already claimed by a sale in this frame, before X4 updates its ownership.
    pub sale_ships: Cell<[u64; SLOTS * RECORDS_CAP]>,
    /// Occupied entries for this frame.
    pub sale_count: Cell<usize>,
    /// Exclusive end of a checked sale in the slot's current batch, zero without a sale.
    pub sale_end: Cell<[usize; SLOTS]>,
    /// Only confirmed sales at the same tick share the list.
    pub sale_tick: Cell<u64>,
    /// The batches through in the frame's tick, folded.
    pub frame_hash: Cell<u64>,
    /// The batches through in the frame's tick.
    pub frame_batches: Cell<c_uint>,
    /// The arena's bytes used.
    pub arena_used: Cell<c_uint>,
    /// ui_construct's switch: the construction ID counter is kept canonical.
    pub cid_on: Cell<c_int>,
    /// ui_construct's pins held and its functions bound.
    pub construct_ready: Cell<c_int>,
    /// The batch as it goes out (C's flush-local static buffer).
    pub batch: Cell<[u8; BATCH_MAX]>,
    /// The arming's text of a missing or refused claim (C's arm-local static `missing`).
    pub missing: Cell<[u8; 64]>,
    /// The arming's text of a failed pin of this module (C's static `pin_why[32]`).
    pub build_pin_why: Cell<[u8; 32]>,
    /// The arming's text of a failed pin of ui_construct (C's static `pin_why[40]`).
    pub construct_pin_why: Cell<[u8; 40]>,
    /// gate.ui_build_add's record bytes (C's Lua-local static buffer).
    pub lua_record: Cell<[u8; BATCH_MAX]>,
    /// gate.ui_build_step's Lua record in hex (C's Lua-local static buffer).
    pub lua_hex: Cell<[u8; 2 * BATCH_MAX + 1]>,
}

/// The one state.
pub static STATE: State = State {
    arena: Arena(Cell::new([0; ARENA_BYTES])),
    hidden: Hidden(Cell::new([0; HIDDEN_BYTES])),
    armed: Cell::new(0),
    factions: Cell::new(0),
    arm_why: Cell::new(CText::of(c"-")),
    guard_of: Cell::new([0; CLAIMS]),
    claim_at: Cell::new([NO_CLAIM; GUARD_MAX]),
    faction_id: Cell::new([[0; FACTION_ID_BYTES]; SLOTS]),
    fns: Cell::new(Fns::EMPTY),
    ring: Cell::new([Refusal::EMPTY; RING]),
    ring_head: Cell::new(0),
    ring_tail: Cell::new(0),
    captured: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    batches_out: AtomicI64::new(0),
    parts_out: AtomicI64::new(0),
    dropped: AtomicI64::new(0),
    parts_in: AtomicI64::new(0),
    torn: AtomicI64::new(0),
    batches_in: AtomicI64::new(0),
    records_ran: AtomicI64::new(0),
    records_skipped: AtomicI64::new(0),
    lua_records: AtomicI64::new(0),
    checks: AtomicI64::new(0),
    plan_captured: AtomicI64::new(0),
    plan_refused: AtomicI64::new(0),
    plan_ran: AtomicI64::new(0),
    plan_valid: AtomicI64::new(0),
    plan_skipped: AtomicI64::new(0),
    plan_ids_rewound: AtomicI64::new(0),
    plan_ids_rewinds: AtomicI64::new(0),
    plan_last_why: Cell::new(CText::of(c"-")),
    own_scopes: AtomicI64::new(0),
    open: Cell::new([0; BATCH_CAP]),
    open_length: Cell::new(0),
    open_records: Cell::new(0),
    open_sale: Cell::new(Quote::EMPTY),
    open_strings: Cell::new(0),
    open_claim: Cell::new([0; RECORDS_CAP]),
    open_string_at: Cell::new([0; STRINGS_CAP]),
    open_pool: Cell::new([0; BATCH_CAP]),
    open_pool_length: Cell::new(0),
    seq: Cell::new(0),
    flushing: Cell::new(0),
    record_buffer: Cell::new([0; BATCH_CAP]),
    record_pool: Cell::new([0; BATCH_CAP]),
    tokens: Cell::new([0; RECORDS_CAP]),
    own_enter: Cell::new(None),
    own_leave: Cell::new(None),
    rx: Cell::new([Rx::EMPTY; SLOTS]),
    frame_tick: Cell::new(0),
    sale_ships: Cell::new([0; SLOTS * RECORDS_CAP]),
    sale_count: Cell::new(0),
    sale_end: Cell::new([0; SLOTS]),
    sale_tick: Cell::new(0),
    frame_hash: Cell::new(0),
    frame_batches: Cell::new(0),
    arena_used: Cell::new(0),
    cid_on: Cell::new(0),
    construct_ready: Cell::new(0),
    batch: Cell::new([0; BATCH_MAX]),
    missing: Cell::new([0; 64]),
    build_pin_why: Cell::new([0; 32]),
    construct_pin_why: Cell::new([0; 40]),
    lua_record: Cell::new([0; BATCH_MAX]),
    lua_hex: Cell::new([0; 2 * BATCH_MAX + 1]),
};
