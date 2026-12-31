//! What UI compslot keeps. Armed on the UI thread; a call of ours (peek or apply) is written by the thread that runs
//! it (UI thread at a capture, frame thread at an apply); counters are interlocked; the status row reads any time.
use x4::{Address, AtomicI32, AtomicI64, Cell, Flag};

use super::c_api::{
    CanonSeatedFn, DetailsFn, ExportFn, HackFn, IsHackFn, LuaFn, LuaNumberFn, MessageFn, PanelInfoFn,
    PerformFn, TeleportFn, TransportFn, ZoneFn,
};
use super::types::{MODE_PASS, NO_INDEX, SHADOW_SLOTS};

/// The guard entries claimed and the pins found at arming (UI thread).
#[repr(C)]
pub struct Arming {
    /// The module is on (uics_on).
    pub on: Flag,
    /// Armed (uics_armed).
    pub armed: Flag,
    /// PerformCompSlotPlayerAction's guard entry, NO_INDEX none (uics_index).
    pub export_index: Cell<u32>,
    /// TransportPlayerToTarget's guard entry (uics_transport_index).
    pub transport_index: Cell<u32>,
    /// The Lua PerformAction's guard entry (uics_action_index).
    pub action_index: Cell<u32>,
    /// StartControlPanelHack's guard entry (uics_hack_index).
    pub hack_index: Cell<u32>,
    /// TeleportPlayerTo's guard entry (uics_teleport_index).
    pub teleport_index: Cell<u32>,
    /// The hack's execute and GetControlPanelInfo matched their pins (uics_hack_pinned).
    pub hack_pinned: Flag,
    /// ControlPositionAction's possible and execute matched their pins (uics_seat_pinned).
    pub seat_pinned: Flag,
    /// The map's Teleport from a spacesuit (uics_goto_suit_on; native_gate_suit_teleport, gate.ui_compslot's second
    /// argument).
    pub goto_suit_on: Flag,
}

/// X4's functions the module calls: set at arming (the Lua number by ui_guard's Lua method); tests set their own.
#[repr(C)]
pub struct Functions {
    /// The UI message of an id (uics_message_fn).
    pub message: Cell<Option<MessageFn>>,
    /// GetMessageDetails3 (uics_details_fn).
    pub details: Cell<Option<DetailsFn>>,
    /// X4's lua_tonumber, set by gate.ui_compslot (uics_lua_number).
    pub lua_number: Cell<Option<LuaNumberFn>>,
    /// GetControlPanelInfo (uics_panel_info_fn).
    pub panel_info: Cell<Option<PanelInfoFn>>,
}

/// A call of ours through the export: written by the thread that runs it.
#[repr(C)]
pub struct Call {
    /// PASS, PEEK or APPLY, interlocked (uics_mode).
    pub mode: AtomicI32,
    /// The thread running the call (uics_thread).
    pub thread: Cell<u32>,
    /// The class the hooks saw (uics_seen).
    pub seen: Cell<u32>,
    /// The class an apply expects (uics_expected).
    pub expected: Cell<u32>,
    /// A peeked ControlPositionAction's control position, 0 none (uics_seen_position).
    pub seen_position: Cell<i32>,
    /// The perform ran in an apply (uics_ran).
    pub ran: Cell<i32>,
    /// X4's answer to that perform; a control position's is not kept (uics_did).
    pub did: Cell<i32>,
    /// The last class decided on (uics_last; the status row).
    pub last: Cell<u32>,
}

/// Slot 1's seat at the apply: the action's vtable copied with its check answered yes (the apply's thread).
#[repr(C, align(16))]
pub struct Shadow {
    /// The word before the vtable and its slots, copied; the action points at word 1 meanwhile (uics_shadow).
    pub words: Cell<[u64; 1 + SHADOW_SLOTS]>,
    /// The action that has the copy, NULL none (uics_shadow_action).
    pub action: Cell<Address>,
}

/// The status row's counters, interlocked.
#[repr(C)]
pub struct Counts {
    /// Clicks pushed as events (uics_captured).
    pub captured: AtomicI64,
    /// Clicks refused (uics_refused).
    pub refused: AtomicI64,
    /// Events applied (uics_applied).
    pub applied: AtomicI64,
    /// Events stale at the apply (uics_stale).
    pub stale: AtomicI64,
    /// Performs passed to X4 outside a call of ours (uics_passed).
    pub passed: AtomicI64,
    /// Peeks (uics_peeks).
    pub peeks: AtomicI64,
    /// Faults caught (uics_faults).
    pub faults: AtomicI64,
    /// Deep scan starts run as X4's own (uics_scans).
    pub scans: AtomicI64,
    /// Crate requests refused or faulted.
    pub crate_stale: AtomicI64,
    /// Crates opened for this player.
    pub crate_applied: AtomicI64,
    /// Crafting benches, consoles and map actions opened on this client.
    pub consoles: AtomicI64,
    /// Slot k's seat clicks recorded (uics_seat_clicks).
    pub seat_clicks: AtomicI64,
    /// Chair probes triggered by a click.
    pub seat_whys: AtomicI64,
    /// Validated fallback events posted.
    pub seat_picks: AtomicI64,
    /// The target system's instant actions (uics_instant).
    pub instant: AtomicI64,
    /// Transporter menus opened (uics_menus).
    pub menus: AtomicI64,
    /// Transports captured (uics_transports).
    pub transports: AtomicI64,
    /// Transports to a place (uics_travels; not in the row).
    pub travels: AtomicI64,
    /// "Go to Ship" captured (uics_goto_captured).
    pub goto_captured: AtomicI64,
    /// "Go to Ship" refused (uics_goto_refused).
    pub goto_refused: AtomicI64,
    /// "Go to Ship" applied (uics_goto_applied).
    pub goto_applied: AtomicI64,
    /// "Go to Ship" stale (uics_goto_stale).
    pub goto_stale: AtomicI64,
    /// "Go to Ship" applied from a spacesuit (uics_goto_suits).
    pub goto_suits: AtomicI64,
    /// Control panel questions opened (uics_hack_menus).
    pub hack_menus: AtomicI64,
    /// Control panel clicks refused (uics_hack_refused).
    pub hack_refused: AtomicI64,
    /// Hacks captured (uics_hack_captured).
    pub hack_captured: AtomicI64,
    /// Hacks applied (uics_hack_applied).
    pub hack_applied: AtomicI64,
    /// Hacks stale (uics_hack_stale).
    pub hack_stale: AtomicI64,
    /// Seats applied with the check answered yes (uics_seat_forced).
    pub seat_forced: AtomicI64,
    /// Seats applied as X4's own perform (uics_seat_plain).
    pub seat_plain: AtomicI64,
    /// Slot 1's clicks on another player's ship's seat refused (uics_other_seats).
    pub other_seats: AtomicI64,
    /// Slot 1's posts aboard another player's ship (uics_posts_aboard).
    pub posts_aboard: AtomicI64,
    /// People clicked on foot (uics_talks).
    pub talks: AtomicI64,
    /// People taken by the Lua core (uics_talks_taken).
    pub talks_taken: AtomicI64,
    /// Bomb actions applied (uics_bomb_applied).
    pub bomb_applied: AtomicI64,
    /// Bomb actions stale (uics_bomb_stale).
    pub bomb_stale: AtomicI64,
    /// Devices and match speed switched (uics_switch_applied).
    pub switch_applied: AtomicI64,
    /// Switches stale (uics_switch_stale).
    pub switch_stale: AtomicI64,
    /// Switches X4 was asked for and refused (uics_switch_refused).
    pub switch_refused: AtomicI64,
}

/// Test seams: each in place of X4's function or the guard's trampoline when set (C tests only).
#[repr(C)]
pub struct Seams {
    /// In place of the guard's trampoline of PerformAction (uics_lua_original).
    pub lua_original: Cell<Option<LuaFn>>,
    /// In place of X4's class test (uics_zone_test).
    pub zone: Cell<Option<ZoneFn>>,
    /// In place of the guard's trampoline of TransportPlayerToTarget (uics_transport_test).
    pub transport: Cell<Option<TransportFn>>,
    /// In place of the guard's trampoline of StartControlPanelHack (uics_hack_test).
    pub hack: Cell<Option<HackFn>>,
    /// In place of X4's GetControlPanelInfo (uics_ishack_test).
    pub ishack: Cell<Option<IsHackFn>>,
    /// In place of the guard's trampoline of TeleportPlayerTo (uics_teleport_test).
    pub teleport: Cell<Option<TeleportFn>>,
    /// In place of pfslot_canon_seated at "Go to Ship" (uics_canon_seated_test).
    pub canon_seated: Cell<Option<CanonSeatedFn>>,
    /// In place of the guard's trampoline of the export (uics_export_test).
    pub export: Cell<Option<ExportFn>>,
    /// In place of the hooks' trampolines, single and multi (uics_perform_test).
    pub perform: Cell<[Option<PerformFn>; 2]>,
    /// In place of pfslot_canon_seated at a post aboard (uics_post_seated_test).
    pub post_seated: Cell<Option<CanonSeatedFn>>,
    /// The pilot's control position in place of X4's, 0 none (uics_pilot_position_test).
    pub pilot_position: Cell<i32>,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Arming and the claimed entries.
    pub arming: Arming,
    /// X4's functions.
    pub functions: Functions,
    /// The call in progress.
    pub call: Call,
    /// The seat's shadow vtable.
    pub shadow: Shadow,
    /// A person clicked on foot, kept for the Lua core's frame (UI thread) (uics_talk).
    pub talk: Cell<u64>,
    /// Capture slot of a validated camera pick.
    pub hint_slot: Cell<u32>,
    /// Session tick of the pick.
    pub hint_tick: Cell<u64>,
    /// The status row's counters.
    pub counts: Counts,
    /// Test seams.
    pub seams: Seams,
}

/// A zero counter.
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The one state.
pub static STATE: State = State {
    arming: Arming {
        on: Flag::new(false),
        armed: Flag::new(false),
        export_index: Cell::new(NO_INDEX),
        transport_index: Cell::new(NO_INDEX),
        action_index: Cell::new(NO_INDEX),
        hack_index: Cell::new(NO_INDEX),
        teleport_index: Cell::new(NO_INDEX),
        hack_pinned: Flag::new(false),
        seat_pinned: Flag::new(false),
        goto_suit_on: Flag::new(true),
    },
    functions: Functions {
        message: Cell::new(None),
        details: Cell::new(None),
        lua_number: Cell::new(None),
        panel_info: Cell::new(None),
    },
    call: Call {
        mode: AtomicI32::new(MODE_PASS),
        thread: Cell::new(0),
        seen: Cell::new(0),
        expected: Cell::new(0),
        seen_position: Cell::new(0),
        ran: Cell::new(0),
        did: Cell::new(0),
        last: Cell::new(0),
    },
    shadow: Shadow { words: Cell::new([0; 1 + SHADOW_SLOTS]), action: Cell::new(Address::NULL) },
    talk: Cell::new(0),
    hint_slot: Cell::new(0),
    hint_tick: Cell::new(0),
    counts: Counts {
        captured: ZERO,
        refused: ZERO,
        applied: ZERO,
        stale: ZERO,
        passed: ZERO,
        peeks: ZERO,
        faults: ZERO,
        scans: ZERO,
        crate_stale: ZERO,
        crate_applied: ZERO,
        consoles: ZERO,
        seat_clicks: ZERO,
        seat_whys: ZERO,
        seat_picks: ZERO,
        instant: ZERO,
        menus: ZERO,
        transports: ZERO,
        travels: ZERO,
        goto_captured: ZERO,
        goto_refused: ZERO,
        goto_applied: ZERO,
        goto_stale: ZERO,
        goto_suits: ZERO,
        hack_menus: ZERO,
        hack_refused: ZERO,
        hack_captured: ZERO,
        hack_applied: ZERO,
        hack_stale: ZERO,
        seat_forced: ZERO,
        seat_plain: ZERO,
        other_seats: ZERO,
        posts_aboard: ZERO,
        talks: ZERO,
        talks_taken: ZERO,
        bomb_applied: ZERO,
        bomb_stale: ZERO,
        switch_applied: ZERO,
        switch_stale: ZERO,
        switch_refused: ZERO,
    },
    seams: Seams {
        lua_original: Cell::new(None),
        zone: Cell::new(None),
        transport: Cell::new(None),
        hack: Cell::new(None),
        ishack: Cell::new(None),
        teleport: Cell::new(None),
        canon_seated: Cell::new(None),
        export: Cell::new(None),
        perform: Cell::new([None; 2]),
        post_seated: Cell::new(None),
        pilot_position: Cell::new(0),
    },
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// A counter's value as C's plain read of a volatile LONG64 (one plain load).
pub fn count(counter: &AtomicI64) -> i64 {
    counter.load(x4::Ordering::Relaxed)
}

/// C's `counter = 0` on a volatile LONG64 (one plain store).
pub fn clear(counter: &AtomicI64) {
    counter.store(0, x4::Ordering::Relaxed);
}
