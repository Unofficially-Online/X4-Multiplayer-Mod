//! What the conversation owner keeps: the arming, the owner of now with its tick and hold, the owner a release
//! ended (UI thread, the apply and the probe's frame), X4's replaced functions, the owner's screen, the counters
//! (atomic as C's Interlocked).
use core::ffi::{c_int, c_uint};

use x4::{Address, AtomicI64, CText, Cell, Ordering};

use super::types::{DialogFn, DispatchFn, EVENTS, ExecuteFn, GRACE, MenuFn, StateFn};
use super::waiting_talks::{KEPT, Talk};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The owner rule is armed (cvo_armed).
    pub armed: Cell<c_int>,
    /// The four dispatch slots hold our wrappers (cvo_installed).
    pub installed: Cell<c_int>,
    /// The conversation's owner slot, 0 nobody (cvo_owner).
    pub owner: Cell<c_uint>,
    /// Owner for the duration of a conversation event, including late finished events.
    pub event_slot: Cell<c_uint>,
    /// The tick the owner took it (cvo_owner_tick).
    pub owner_tick: Cell<u64>,
    /// The slot of the last click for the conversation that was applied, and its tick (cvo_click_slot).
    pub click: Cell<c_uint>,
    /// That tick (cvo_click_tick).
    pub click_tick: Cell<u64>,
    /// The slot whose next click for the conversation names a person whom not every PC has, 0 none (cvo_alone_slot).
    pub next_alone: Cell<c_uint>,
    /// The owner's talk is with such a person (cvo_talk_alone).
    pub alone: Cell<c_int>,
    /// The owner's hold while the manager stays idle (cvo_owner_grace).
    pub owner_grace: Cell<c_uint>,
    /// Takes by the owner again before anything started (cvo_again).
    pub again: AtomicI64,
    /// Conversations assigned by the initiating MD frame.
    pub md_taken: AtomicI64,
    /// Requests queued inside a secondary player's MD frame.
    pub md_queued: AtomicI64,
    /// That frame's slot, consumed by the next unowned start.
    pub pending: Cell<u32>,
    /// Tick at which the request was queued.
    pub pending_tick: Cell<u64>,
    /// X4MP_TALK_WAITS: a waiting talk stays its own player's (cvo_waits_on).
    pub waits_on: Cell<c_int>,
    /// So many talks of scripts wait or run up now (cvo_waits_count).
    pub waits_count: Cell<c_uint>,
    /// Those talks, the oldest first.
    pub waits_talk: Cell<[Talk; KEPT]>,
    /// Talks scripts queued.
    pub waits_queued: AtomicI64,
    /// Of them begun.
    pub waits_begun: AtomicI64,
    /// Begun after more than `MD_PENDING` ticks.
    pub waits_late: AtomicI64,
    /// Those the rule before this one gave to another player or to nobody (cvo_waits_mended).
    pub waits_mended: AtomicI64,
    /// Player 1's own.
    pub waits_first: AtomicI64,
    /// Gone without a beginning, or no room.
    pub waits_lost: AtomicI64,
    /// Begun while somebody held the talk.
    pub waits_held: AtomicI64,
    /// Of them given to their own player, the holder's not having begun.
    pub waits_handed: AtomicI64,
    /// Of them begun straight behind the holder's own, which was over.
    pub waits_followed: AtomicI64,
    /// A talk has begun since the owner took it: known before the next look at the manager's state.
    pub waits_runs: Cell<bool>,
    /// The original script action in the start vtable.
    pub start_original: Cell<Option<ExecuteFn>>,
    /// Our Execute wrapper holds the slot.
    pub start_installed: Cell<i32>,
    /// The conversation manager accessor, replaceable by the test fixture.
    pub manager: Cell<Option<extern "C" fn() -> Address>>,
    /// The manager left idle since the owner took it (cvo_owner_left_idle).
    pub owner_left_idle: Cell<c_int>,
    /// native_gate_conversation_ends (cvo_ends_on).
    pub ends_on: Cell<c_int>,
    /// The owner the last release ended (cvo_ended).
    pub ended: Cell<c_uint>,
    /// That release's tick (cvo_ended_tick).
    pub ended_tick: Cell<u64>,
    /// Finished events given to the ended owner (cvo_ended_dispatches).
    pub ended_dispatches: AtomicI64,
    /// X4's four dispatch functions (cvo_original).
    pub original: Cell<[Option<DispatchFn>; EVENTS]>,
    /// The manager's state reader; tests replace it (cvo_state).
    pub state_reader: Cell<Option<StateFn>>,
    /// Takes that got the conversation (cvo_taken).
    pub taken: AtomicI64,
    /// Takes refused: another owner, or the manager not idle (cvo_busy).
    pub busy: AtomicI64,
    /// Owners released when the manager went idle again (cvo_released).
    pub released: AtomicI64,
    /// Owners whose hold ran out with nothing started (cvo_expired).
    pub expired: AtomicI64,
    /// Events dispatched (cvo_dispatches).
    pub dispatches: AtomicI64,
    /// Events run in a scope we entered (cvo_scoped).
    pub scoped: AtomicI64,
    /// Events already inside the owner's scope (cvo_inside).
    pub inside: AtomicI64,
    /// Events of slots 2+ that found another scope open (cvo_unscoped).
    pub unscoped: AtomicI64,
    /// Scopes whose leave failed (cvo_leave_failed).
    pub leave_failed: AtomicI64,
    /// Answers refused to a slot that is not the owner (cvo_refused).
    pub refused: AtomicI64,
    /// Why arming failed, or slot_changed; "-" (cvo_why).
    pub why: Cell<CText>,
    /// X4's dialog listener start (cvo_dialog_original).
    pub dialog_original: Cell<Option<DialogFn>>,
    /// X4's menu open (cvo_menu_original).
    pub menu_original: Cell<Option<MenuFn>>,
    /// The menu slot we swapped (cvo_menu_slot_at).
    pub menu_slot_at: Cell<Address>,
    /// The dialog slot holds our listener (cvo_dialog_installed).
    pub dialog_installed: Cell<c_int>,
    /// The menu slot holds our menu open (cvo_menu_installed).
    pub menu_installed: Cell<c_int>,
    /// The menu interface's vtable, as an RVA (cvo_menu_vtable_rva; written by the kept C search).
    pub menu_vtable_rva: Cell<usize>,
    /// Dialogs shown on this client (cvo_dialogs_shown).
    pub dialogs_shown: AtomicI64,
    /// Dialogs of another slot's conversation held back (cvo_dialogs_hidden).
    pub dialogs_hidden: AtomicI64,
    /// Conversation menus shown on this client (cvo_menus_shown).
    pub menus_shown: AtomicI64,
    /// Conversation menus of another slot's conversation held back (cvo_menus_hidden).
    pub menus_hidden: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    armed: Cell::new(0),
    installed: Cell::new(0),
    owner: Cell::new(0),
    event_slot: Cell::new(0),
    owner_tick: Cell::new(0),
    click: Cell::new(0),
    click_tick: Cell::new(0),
    next_alone: Cell::new(0),
    alone: Cell::new(0),
    owner_grace: Cell::new(GRACE),
    again: AtomicI64::new(0),
    md_taken: AtomicI64::new(0),
    md_queued: AtomicI64::new(0),
    pending: Cell::new(0),
    pending_tick: Cell::new(0),
    waits_on: Cell::new(0),
    waits_count: Cell::new(0),
    waits_talk: Cell::new([Talk::NONE; KEPT]),
    waits_queued: AtomicI64::new(0),
    waits_begun: AtomicI64::new(0),
    waits_late: AtomicI64::new(0),
    waits_mended: AtomicI64::new(0),
    waits_first: AtomicI64::new(0),
    waits_lost: AtomicI64::new(0),
    waits_held: AtomicI64::new(0),
    waits_handed: AtomicI64::new(0),
    waits_followed: AtomicI64::new(0),
    waits_runs: Cell::new(false),
    start_original: Cell::new(None),
    start_installed: Cell::new(0),
    manager: Cell::new(None),
    owner_left_idle: Cell::new(0),
    ends_on: Cell::new(0),
    ended: Cell::new(0),
    ended_tick: Cell::new(0),
    ended_dispatches: AtomicI64::new(0),
    original: Cell::new([None; EVENTS]),
    state_reader: Cell::new(None),
    taken: AtomicI64::new(0),
    busy: AtomicI64::new(0),
    released: AtomicI64::new(0),
    expired: AtomicI64::new(0),
    dispatches: AtomicI64::new(0),
    scoped: AtomicI64::new(0),
    inside: AtomicI64::new(0),
    unscoped: AtomicI64::new(0),
    leave_failed: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    why: Cell::new(CText::of(c"-")),
    dialog_original: Cell::new(None),
    menu_original: Cell::new(None),
    menu_slot_at: Cell::new(Address::new(0)),
    dialog_installed: Cell::new(0),
    menu_installed: Cell::new(0),
    menu_vtable_rva: Cell::new(0),
    dialogs_shown: AtomicI64::new(0),
    dialogs_hidden: AtomicI64::new(0),
    menus_shown: AtomicI64::new(0),
    menus_hidden: AtomicI64::new(0),
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, Ordering::SeqCst);
}

/// A counter set to 0 (C's plain store to a volatile counter).
pub fn clear(counter: &AtomicI64) {
    counter.store(0, Ordering::SeqCst);
}

/// Why arming failed, or slot_changed (or "-"), as C assigns a string literal to cvo_why.
pub fn set_why(why: &'static core::ffi::CStr) {
    STATE.why.set(CText::of(why));
}
