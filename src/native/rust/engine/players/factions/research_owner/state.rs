//! What research owner keeps: arming and the ten sites' bytes (UI thread at arming and restore), the open exchange
//! and the pending slot (frame thread), the kinds last known, counters (interlocked) and the replaceable natives
//! the C tests swap for stand-ins.
use x4::c::c_char;
use x4::patch::CodePage;
use x4::{AtomicI64, CText, Cell, Flag};

use super::c_api::{
    CanonicalFn, FactionFn, PlayerFn, ScopeEnterFn, ScopeLeaveFn, canonical_native, faction_native,
    player_native, scope_enter_native, scope_leave_native,
};
use super::types::{
    CANCEL_KEEP, CancelRecord, EMPTY_CANCEL, KIND_SLOTS, OWNER_CALL_BYTES, PAGE_BYTES, SITE_COUNT,
    USE_CALL_BYTES, WARE_ID_BYTES,
};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Armed by gate.research_per_faction(1) (UI thread).
    pub armed: Flag,
    /// The ten sites are ours (UI thread).
    pub installed: Flag,
    /// What refused arming, "-" none (the status row).
    pub why: Cell<CText>,
    /// Our near page with the four stubs, None until the first install (never freed).
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// Each owner question's bytes as X4 had them.
    pub owner_original: Cell<[[u8; OWNER_CALL_BYTES]; SITE_COUNT]>,
    /// Each owner question's bytes as we write them (`call stub; nop`).
    pub owner_patched: Cell<[[u8; OWNER_CALL_BYTES]; SITE_COUNT]>,
    /// Each use's call as X4 had it.
    pub use_original: Cell<[[u8; USE_CALL_BYTES]; SITE_COUNT]>,
    /// Each use's call as we write it (`call` its stub).
    pub use_patched: Cell<[[u8; USE_CALL_BYTES]; SITE_COUNT]>,
    /// The slot whose library and player 1's are exchanged now, 0 none (frame thread).
    pub open: Cell<u32>,
    /// Between an owner question and the call after it: the slot whose module it is, 0 none (frame thread).
    pub pending: Cell<u32>,
    /// Number of cancellation snapshots published.
    pub cancels: AtomicI64,
    /// Last four snapshots in a ring, for status only.
    pub cancel_recs: Cell<[CancelRecord; CANCEL_KEEP]>,
    /// Each slot's kind as last known (KIND_*): a slot without a ship has no faction to ask.
    pub kind: Cell<[u8; KIND_SLOTS]>,
    /// Library exchanges made (interlocked).
    pub exchanges: AtomicI64,
    /// Exchanges refused because one was open (interlocked).
    pub nested: AtomicI64,
    /// Owner questions answered (interlocked).
    pub finishes: AtomicI64,
    /// Research added on a slot's player (interlocked).
    pub credited: AtomicI64,
    /// Production events given a slot's player as source (interlocked).
    pub told: AtomicI64,
    /// Item questions asked of a slot's library (interlocked).
    pub asked: AtomicI64,
    /// Adds made without a slot scope (interlocked).
    pub unscoped: AtomicI64,
    /// Exchanges lost after an add inside an open one (interlocked).
    pub lost: AtomicI64,
    /// Owner questions off the frame thread that X4 answered otherwise (interlocked).
    pub offthread: AtomicI64,
    /// Library notices kept to a slot's own cues (interlocked).
    pub private: AtomicI64,
    /// The five notice getters read as X4 has them (checked at arming).
    pub notices_ok: Flag,
    /// The researchables list is exchanged with the library (native_gate_research_known; armed after the library).
    pub known: Flag,
    /// Why it is not: "off", "library_off", "open", "pins", "type"; "-" armed.
    pub known_why: Cell<CText>,
    /// Influence and diplomacy agents are exchanged with the library (native_gate_diplomacy_company; armed after it).
    pub diplomacy: Flag,
    /// Why they are not: "off", "library_off", "open", "pins"; "-" armed.
    pub diplomacy_why: Cell<CText>,
    /// The slot of the last credited research (the status row).
    pub last_slot: Cell<u32>,
    /// The ware ID of the last credited research, "-" none (the status row).
    pub last_ware: Cell<[c_char; WARE_ID_BYTES]>,
    /// The players (C tests replace it; else pilot_slots').
    pub player: Cell<Option<PlayerFn>>,
    /// A slot's faction (C tests replace it; else ui_trade's).
    pub faction: Cell<Option<FactionFn>>,
    /// X4's own player faction as it stands outside every scope (C tests replace it).
    pub canonical: Cell<Option<CanonicalFn>>,
    /// Slot k's own scope opens (C tests replace it; else pilot_slots').
    pub scope_enter: Cell<Option<ScopeEnterFn>>,
    /// Slot k's own scope closes (C tests replace it; else pilot_slots').
    pub scope_leave: Cell<Option<ScopeLeaveFn>>,
}

/// "-" in a ware ID buffer (C's `char rsch_last_ware[48] = "-"`).
const NO_WARE: [c_char; WARE_ID_BYTES] = {
    let mut text = [0; WARE_ID_BYTES];
    text[0] = b'-' as c_char;
    text
};

/// The one state.
pub static STATE: State = State {
    armed: Flag::new(false),
    installed: Flag::new(false),
    why: Cell::new(CText::of(c"-")),
    page: Cell::new(None),
    owner_original: Cell::new([[0; OWNER_CALL_BYTES]; SITE_COUNT]),
    owner_patched: Cell::new([[0; OWNER_CALL_BYTES]; SITE_COUNT]),
    use_original: Cell::new([[0; USE_CALL_BYTES]; SITE_COUNT]),
    use_patched: Cell::new([[0; USE_CALL_BYTES]; SITE_COUNT]),
    open: Cell::new(0),
    pending: Cell::new(0),
    cancels: AtomicI64::new(0),
    cancel_recs: Cell::new([EMPTY_CANCEL; CANCEL_KEEP]),
    kind: Cell::new([0; KIND_SLOTS]),
    exchanges: AtomicI64::new(0),
    nested: AtomicI64::new(0),
    finishes: AtomicI64::new(0),
    credited: AtomicI64::new(0),
    told: AtomicI64::new(0),
    asked: AtomicI64::new(0),
    unscoped: AtomicI64::new(0),
    lost: AtomicI64::new(0),
    offthread: AtomicI64::new(0),
    private: AtomicI64::new(0),
    notices_ok: Flag::new(false),
    known: Flag::new(false),
    known_why: Cell::new(CText::of(c"off")),
    diplomacy: Flag::new(false),
    diplomacy_why: Cell::new(CText::of(c"off")),
    last_slot: Cell::new(0),
    last_ware: Cell::new(NO_WARE),
    player: Cell::new(Some(player_native as PlayerFn)),
    faction: Cell::new(Some(faction_native as FactionFn)),
    canonical: Cell::new(Some(canonical_native as CanonicalFn)),
    scope_enter: Cell::new(Some(scope_enter_native as ScopeEnterFn)),
    scope_leave: Cell::new(Some(scope_leave_native as ScopeLeaveFn)),
};
