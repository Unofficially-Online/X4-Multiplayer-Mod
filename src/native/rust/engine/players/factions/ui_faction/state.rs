//! What the faction family keeps. Arming, capture, the view and the apply on the UI thread; the pass on the frame
//! thread; the counters interlocked (the status row reads them from any thread).
use x4::{Address, AtomicI64, CText, Cell, Flag, data};

use super::c_api::{EntryFn, GUARD_ENTRIES_MAX, PLAYER_SLOTS, PinTablePointer};
use super::claims::{CLAIMS, COUNT as CLAIM_COUNT};
use super::reads_resolve::COUNT as READS;
use super::types::{
    ARENA_BYTES, Claim, KINDS, Mapping, Pin, RECORD_MAX, RING, Refusal, Rx, STRING_MAX, TOKENS,
};

/// Pinned ranges (UIFAC_PIN_COUNT).
pub const PIN_COUNT: usize = 12;

/// A pin row from a function fact.
const fn pin_of(function: &x4::facts::Function) -> Pin {
    Pin { rva: function.rva, size: function.size, sha: CText::from_c(function.sha) }
}

/// The decode arena, 16-byte aligned as C's `__attribute__((aligned(16)))`.
#[repr(C, align(16))]
pub struct Arena {
    /// The bytes; records and strings built for one run (C's uifac_arena).
    pub bytes: Cell<[u8; ARENA_BYTES]>,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Pins in the table checked (tests set it).
    pub pin_count: Cell<u32>,
    /// What the managers' layout, the creates and the entity's settings rely on (build 9.00).
    pub pin_table: Cell<[Pin; PIN_COUNT]>,
    /// The table checked (tests point it at their own).
    pub pin_table_at: Cell<PinTablePointer>,
    /// Where a claimed function is, a test's stand-in; NULL: the guard entry (cleared at arming).
    pub entry_fn: Cell<EntryFn>,
    /// Armed: claims made.
    pub armed: Flag,
    /// Pins checked: 0 not yet, 1 matched, -1 failed.
    pub pins_checked: Cell<i32>,
    /// The replay's stop reason, "-" none.
    pub why: Cell<CText>,
    /// Why arming refused, "-" none.
    pub arm_why: Cell<CText>,
    /// The claim of each guard entry, by index into the claims (C keeps pointers).
    pub claim_at: Cell<[Option<u8>; GUARD_ENTRIES_MAX as usize]>,
    /// Each claim's guard entry.
    pub guard_of: Cell<[u16; CLAIM_COUNT]>,
    /// Each of X4's readers' guard entry (`reads_resolve`).
    pub read_of: Cell<[u16; READS]>,
    /// Reads answered by X4's own number of a rule.
    pub reads_mapped: AtomicI64,
    /// Records that named a list or rule of another player's company, by a mod that keeps one for all.
    pub friends_rules: AtomicI64,
    /// Calls about a thing of this player's company in a word that is nobody's: sent from here.
    pub owners_calls: AtomicI64,
    /// The next record's sequence byte (capture).
    pub seq: Cell<u8>,
    /// Tokens answered so far (capture).
    pub token_seq: Cell<u32>,
    /// The pad this PC's player holds (its runtime ID, 0 none; capture).
    pub pad: Cell<u64>,
    /// The step from which X4's page is heard about that pad again (capture).
    pub pad_again: Cell<u64>,
    /// Another slot's next create guessed last (`tokens_resolve::next_theirs`): the slot, the number, the step.
    pub guess: Cell<(u32, u32, u64)>,
    /// Calls captured.
    pub captured: AtomicI64,
    /// Captures refused.
    pub refused: AtomicI64,
    /// Records sent.
    pub records_out: AtomicI64,
    /// Parts sent.
    pub parts_out: AtomicI64,
    /// Records dropped at the send.
    pub dropped: AtomicI64,
    /// Records reassembled.
    pub records_in: AtomicI64,
    /// Parts taken.
    pub parts_in: AtomicI64,
    /// Records torn.
    pub torn: AtomicI64,
    /// Records run.
    pub ran: AtomicI64,
    /// Records skipped.
    pub skipped: AtomicI64,
    /// Runs inside a faction scope.
    pub scopes: AtomicI64,
    /// Runs in the player faction's own scope.
    pub scope_same: AtomicI64,
    /// Tokens mapped.
    pub tokens_mapped: AtomicI64,
    /// Tokens not found.
    pub tokens_unknown: AtomicI64,
    /// FNV of every record run or skipped (the receipt's hash).
    pub hash: Cell<u64>,
    /// Capture refusals, read and emptied by gate.ui_faction_refusals().
    pub ring: Cell<[Refusal; RING as usize]>,
    /// Refusals written.
    pub ring_head: Cell<u32>,
    /// Refusals read.
    pub ring_tail: Cell<u32>,
    /// Tokens and X4's IDs for them.
    pub map: Cell<[Mapping; TOKENS]>,
    /// Mappings kept.
    pub map_count: Cell<u32>,
    /// The next mapping's place.
    pub map_next: Cell<u32>,
    /// The faction view is open (UI thread, local phase).
    pub view_open: Flag,
    /// The view also holds the slot's player settings.
    pub view_settings: Flag,
    /// X4's player faction before the view.
    pub view_saved: Cell<Address>,
    /// The slot's faction the view put in.
    pub view_faction: Cell<Address>,
    /// Views opened.
    pub views: AtomicI64,
    /// Views asked inside an open one.
    pub views_nested: AtomicI64,
    /// Views refused.
    pub views_refused: AtomicI64,
    /// The decode arena.
    pub arena: Arena,
    /// Arena bytes taken by this run.
    pub arena_used: Cell<u32>,
    /// Each slot's record as it reassembles.
    pub rx: [Rx; PLAYER_SLOTS as usize],
    /// The claimed entries (tests read them).
    pub claims: Cell<[Claim; CLAIM_COUNT]>,
    /// Each kind's manager global (0 for none).
    pub manager_rva: Cell<[u32; KINDS]>,
    /// The record being captured (claim_decide's static).
    pub record: Cell<[u8; RECORD_MAX]>,
    /// The missing claim's text (arm_using's static).
    pub missing: Cell<[u8; 80]>,
    /// The failed pin's text (arm's static).
    pub pin_why: Cell<[u8; 40]>,
    /// The slot's faction ID for the run (the Lua run's static).
    pub self_text: Cell<[u8; STRING_MAX as usize + 1]>,
    /// The Lua half's verdict (the Lua run's static).
    pub verdict: Cell<[u8; 48]>,
    /// What the Lua run answers (C's stack buffer; kept here: uirep_async_fail keeps the pointer).
    pub what: Cell<[u8; 160]>,
}

/// The one state.
pub static STATE: State = State {
    pin_count: Cell::new(PIN_COUNT as u32),
    pin_table: Cell::new([
        pin_of(&data::rule_manager::proposed::pin::LIST_OWNED_RULE_IDS_WHOLE),
        pin_of(&data::trade_rule_manager::proposed::pin::LIST_OWNED_RULE_IDS_TO_RET),
        pin_of(&data::blacklist_manager::proposed::function::CREATE),
        pin_of(&data::blacklist::proposed::function::CONSTRUCT),
        pin_of(&data::fight_rule_manager::proposed::pin::CREATE_OWNER),
        pin_of(&data::trade_rule_manager::proposed::function::CREATE),
        pin_of(&data::player::proposed::pin::SET_SHIPS_WAIT_FOR_PLAYER),
        pin_of(&data::player::proposed::pin::SET_TAXI_WAITS_FOR_PLAYER),
        pin_of(&data::player::proposed::pin::SET_GLOBAL_LOADOUT_LEVEL),
        pin_of(&data::player::proposed::pin::SET_TRADE_LOOP_CARGO_RESERVATION),
        super::x4_needs::SET_NOTIFICATION,
        super::x4_needs::LIST_NOTIFICATIONS,
    ]),
    pin_table_at: Cell::new(core::ptr::addr_of!(STATE.pin_table).cast()),
    entry_fn: Cell::new(None),
    armed: Flag::new(false),
    pins_checked: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
    arm_why: Cell::new(CText::of(c"-")),
    claim_at: Cell::new([None; GUARD_ENTRIES_MAX as usize]),
    guard_of: Cell::new([0; CLAIM_COUNT]),
    read_of: Cell::new([GUARD_ENTRIES_MAX as u16; READS]),
    reads_mapped: AtomicI64::new(0),
    friends_rules: AtomicI64::new(0),
    owners_calls: AtomicI64::new(0),
    seq: Cell::new(0),
    token_seq: Cell::new(0),
    pad: Cell::new(0),
    pad_again: Cell::new(0),
    guess: Cell::new((0, 0, 0)),
    captured: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    records_out: AtomicI64::new(0),
    parts_out: AtomicI64::new(0),
    dropped: AtomicI64::new(0),
    records_in: AtomicI64::new(0),
    parts_in: AtomicI64::new(0),
    torn: AtomicI64::new(0),
    ran: AtomicI64::new(0),
    skipped: AtomicI64::new(0),
    scopes: AtomicI64::new(0),
    scope_same: AtomicI64::new(0),
    tokens_mapped: AtomicI64::new(0),
    tokens_unknown: AtomicI64::new(0),
    hash: Cell::new(0),
    ring: Cell::new([Refusal::EMPTY; RING as usize]),
    ring_head: Cell::new(0),
    ring_tail: Cell::new(0),
    map: Cell::new([Mapping::EMPTY; TOKENS]),
    map_count: Cell::new(0),
    map_next: Cell::new(0),
    view_open: Flag::new(false),
    view_settings: Flag::new(false),
    view_saved: Cell::new(Address::NULL),
    view_faction: Cell::new(Address::NULL),
    views: AtomicI64::new(0),
    views_nested: AtomicI64::new(0),
    views_refused: AtomicI64::new(0),
    arena: Arena { bytes: Cell::new([0; ARENA_BYTES]) },
    arena_used: Cell::new(0),
    rx: [const { Rx::new() }; PLAYER_SLOTS as usize],
    claims: Cell::new(CLAIMS),
    manager_rva: Cell::new([
        0,
        data::blacklist_manager::global::INSTANCE.rva,
        data::fight_rule_manager::global::INSTANCE.rva,
        data::trade_rule_manager::global::INSTANCE.rva,
    ]),
    record: Cell::new([0; RECORD_MAX]),
    missing: Cell::new([0; 80]),
    pin_why: Cell::new([0; 40]),
    self_text: Cell::new([0; STRING_MAX as usize + 1]),
    verdict: Cell::new([0; 48]),
    what: Cell::new([0; 160]),
};
