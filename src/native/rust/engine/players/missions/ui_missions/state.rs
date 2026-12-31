//! What the UI missions module keeps: the exports it calls, the Lua number reader, arming, the capture ring and
//! the status counters. All on the UI thread (arming, the guard's hook, the apply); the counters are interlocked.
use x4::state::{CText, Flag};
use x4::{AtomicI64, Cell};

use super::persons_hand::SignalFn;
use super::types::{
    CLAIM_WHY_BYTES, CONV_KINDS, CallFn, CapturedRow, KINDS, LuaNumberFn, NO_ROW, PIN_WHY_BYTES, RING,
    TEXTURE_BYTES,
};

/// The counters of the status row (interlocked; tests read them).
#[repr(C)]
pub struct Counts {
    /// Answers to a fleet ship's question captured (uimis_answers).
    pub answers: AtomicI64,
    /// Mission calls captured, per wire number (uimis_captured).
    pub captured: [AtomicI64; KINDS],
    /// Conversation calls captured, per wire number (uimis_conv_captured).
    pub conv_captured: [AtomicI64; CONV_KINDS],
    /// Mission events applied (uimis_applied).
    pub applied: AtomicI64,
    /// Mission events whose cue is gone (uimis_gone).
    pub gone: AtomicI64,
    /// Calls refused at the capture: no cue, no question, a bad button (uimis_unmapped).
    pub unmapped: AtomicI64,
    /// Captured rows dropped because the ring was full (uimis_rows_lost).
    pub rows_lost: AtomicI64,
    /// Mission offers' interactions captured: the target monitor's clicks on an offer (uimis_offer_talks).
    pub offer_talks: AtomicI64,
    /// People handed over for a mission by this PC's player (persons_hand).
    pub persons_sent: AtomicI64,
    /// Such calls run here, of every player.
    pub persons_applied: AtomicI64,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The mission exports by wire number: the image's (arming) or a test's stand-ins (uimis_fn).
    pub functions: Cell<[Option<CallFn>; KINDS]>,
    /// The export that hands a person over (persons_hand), set at arming.
    pub signal_person: Cell<Option<SignalFn>>,
    /// The Lua number reader the capture uses, set at arming (uimis_lua_number).
    pub lua_number: Cell<Option<LuaNumberFn>>,
    /// Armed (arming).
    pub armed: Flag,
    /// Why arming failed, "-" when armed; a literal or one of the two texts below (uimis_why).
    pub why: Cell<CText>,
    /// The capture ring (the guard's hook writes, gate.ui_missions_rows reads).
    pub rows: Cell<[CapturedRow; RING as usize]>,
    /// The ring's write count (uimis_row_head).
    pub row_head: Cell<u32>,
    /// The ring's read count (uimis_row_tail).
    pub row_tail: Cell<u32>,
    /// The pins: 0 not checked yet, 1 held, -1 failed (uimis_pins_checked).
    pub pins_checked: Cell<i32>,
    /// A mission offer's interaction travels (native_gate_offer_monitor, set by gate.ui_missions; uimis_offer_monitor).
    pub offer_monitor: Cell<i32>,
    /// The offer of the question that is applied now has its person here (gate.ui_missions_run's third argument).
    pub offer_person: Cell<bool>,
    /// The claim refusal's text (C's static in uimis_claim_entries).
    pub claim_why_text: Cell<[u8; CLAIM_WHY_BYTES]>,
    /// The pin refusal's text (C's static in uimis_arm).
    pub pin_why_text: Cell<[u8; PIN_WHY_BYTES]>,
    /// The briefing texture StartBriefing gets by address (C's static in uimis_run).
    pub texture: Cell<[u8; TEXTURE_BYTES]>,
    /// The status row's counters.
    pub counts: Counts,
}

/// A counter's start value.
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The one state.
pub static STATE: State = State {
    functions: Cell::new([None; KINDS]),
    signal_person: Cell::new(None),
    lua_number: Cell::new(None),
    armed: Flag::new(false),
    why: Cell::new(CText::of(c"-")),
    rows: Cell::new([NO_ROW; RING as usize]),
    row_head: Cell::new(0),
    row_tail: Cell::new(0),
    pins_checked: Cell::new(0),
    offer_monitor: Cell::new(0),
    offer_person: Cell::new(false),
    claim_why_text: Cell::new([0; CLAIM_WHY_BYTES]),
    pin_why_text: Cell::new([0; PIN_WHY_BYTES]),
    texture: Cell::new([0; TEXTURE_BYTES]),
    counts: Counts {
        answers: ZERO,
        captured: [ZERO; KINDS],
        conv_captured: [ZERO; CONV_KINDS],
        applied: ZERO,
        gone: ZERO,
        unmapped: ZERO,
        rows_lost: ZERO,
        offer_talks: ZERO,
        persons_sent: ZERO,
        persons_applied: ZERO,
    },
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// A counter's value as C's plain read of a volatile LONG64.
pub fn count(counter: &AtomicI64) -> i64 {
    counter.load(x4::Ordering::Relaxed)
}
