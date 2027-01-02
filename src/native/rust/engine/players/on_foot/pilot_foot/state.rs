//! What the foot module keeps. Armed on the UI thread before the first tick; passes, replays and the context
//! callback on the frame thread; counters interlocked; the status row from any thread. C tests set the X4
//! function pointers to fakes.
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::c_api::{
    HandlerPointers, LockPointer, NO_HANDLERS, NO_LOCK, PostPlayerFn, SetPlayerFn, ShipDocksFn, UndockSetFn,
    WithdrawFn,
};
use super::types::{ContextFn, FootState, PlainFn, RefreshFn};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Armed (UI thread at arming; every neighbour reads it).
    pub armed: Flag,
    /// Failed: stop reason 185 (pilot_foot_body writes it too).
    pub failed: Flag,
    /// X4's context vector entries are ours and the look patch is on.
    pub installed: Flag,
    /// X4's entries and the look site are back (1 until the first install).
    pub restored: Flag,
    /// Pins: 0 not checked, 1 matched, -1 failed.
    pub pins_checked: Cell<i32>,
    /// Replayed: slot 1's FIRST_PERSON context, the last edge applied.
    pub on: Flag,
    /// This client's own FIRST_PERSON context (input side): 1 on, 0 off, -1 unknown.
    pub local_fp: Cell<i32>,
    /// Slot 1's state.
    pub state: Cell<FootState>,
    /// The tick of the replayed GET_UP.
    pub leave_tick: Cell<u64>,
    /// The tick of the last change of state.
    pub transition_tick: Cell<u64>,
    /// "off", "armed", "live", "walking", "docked", "post", "seated", "failed".
    pub stage: Cell<CText>,
    /// The first failure's reason, "-" none.
    pub why: Cell<CText>,
    /// X4's FIRST_PERSON context callback (the image's, or a test's).
    pub context_original: Cell<Option<ContextFn>>,
    /// X4's first-person state, range and action handlers (the image's, or a test's).
    pub handler_pointers: Cell<HandlerPointers>,
    /// This client's own context edges.
    pub edges_local: AtomicI64,
    /// Own edges recorded for slot 1.
    pub edges_recorded: AtomicI64,
    /// Slot 1's edges replayed.
    pub edges_replayed: AtomicI64,
    /// Mouse look captured on this client (pilot_stock counts it).
    pub split_local: AtomicI64,
    /// Mouse look recorded (pilot_stock counts it).
    pub split_recorded: AtomicI64,
    /// Mouse look replayed.
    pub split_replayed: AtomicI64,
    /// The docked menu's GetUp claimed (pilot_foot_guard counts it).
    pub getups_claimed: AtomicI64,
    /// GET_UPs replayed.
    pub getups_replayed: AtomicI64,
    /// Walking passes.
    pub walk_passes: AtomicI64,
    /// PlayerControllers adopted after a sit-down.
    pub adopted: AtomicI64,
    /// GET_UPs X4 did not take (kept seated).
    pub kept_seated: AtomicI64,
    /// K3: the look site in the image (a C test sets its own; null: no patch).
    pub look_site: Cell<Address>,
    /// K3: our word is at the look site.
    pub look_patched: Flag,
    /// K3: look values not recorded because this client's device would not take them.
    pub look_held: AtomicI64,
    /// K3: a scripted mouse look of this client (pilot_stock's drain) stands for a person's device.
    pub look_scripted: Flag,
    /// First-person pick clicks refused (pilot_stock counts it).
    pub refused_pick: AtomicI64,
    /// Aim refused off the seat (pilot_stock counts it).
    pub aim_off_seat: AtomicI64,
    /// The tick's receipt part: the bank hash, 0 while slot 1 sits with its context off.
    pub frame_hash: Cell<u64>,
    /// The tick's receipt part: state, context and post bits.
    pub frame_flag: Cell<u8>,
    /// X4's time lock (the image's, or a test's; null in fixtures without one).
    pub time_lock: Cell<LockPointer>,
    /// Replayed walking state calls on the session clock.
    pub clock_calls: AtomicI64,
    /// Posts taken.
    pub posts: AtomicI64,
    /// Posts left.
    pub post_leaves: AtomicI64,
    /// Replayed GET_UPs out of a chair that is no post.
    pub chair_leaves: AtomicI64,
    /// Tests: in place of X4's player.
    pub post_player_test: Cell<Option<PostPlayerFn>>,
    /// Posts of another player's ship.
    pub posts_other: AtomicI64,
    /// Docks taken from a seated pass.
    pub docks: AtomicI64,
    /// Tests: in place of the movement controller read.
    pub ship_docks_test: Cell<Option<ShipDocksFn>>,
    /// Starts docked at take+1.
    pub docked_starts: AtomicI64,
    /// Starts walking at take+1.
    pub walking_starts: AtomicI64,
    /// Times X4 stood its own player up by itself (the ship they sat in was sold).
    pub put_outs: AtomicI64,
    /// Times an X4 script put its own player from the seat into another room.
    pub moved_outs: AtomicI64,
    /// Moved out so, slot 1 still counts as in the pilot's seat of the ship it stands in: nobody's seat to adopt.
    pub script_seat: Flag,
    /// X4's first-person context refresh (the image's, or a test's).
    pub fp_refresh: Cell<Option<RefreshFn>>,
    /// A foreign SPACE edge was not recorded (+1 off, -1 on), nor the edge answering it; 0 none.
    pub k1_held: Cell<i32>,
    /// Number of reported local menus, or minus one before the first report.
    pub lua_menus: Cell<i32>,
    /// Simulation tick of the last menu report.
    pub lua_menus_tick: Cell<u64>,
    /// Successive passes with an unexplained hold.
    pub stale_run: Cell<u32>,
    /// The holds of the last run that nobody claimed.
    pub stale_left: Cell<u32>,
    /// Player 1's seat at the last pass: none, the pilot's, another (reconcile_apply).
    pub seat_kind: Cell<i32>,
    /// X4's count holds one for that seat.
    pub seat_in: Flag,
    /// An opening diagnostic has been sent for this episode.
    pub stale_on: Flag,
    /// A one-shot local request after closing the chat.
    pub unstuck_due: Flag,
    /// Player::Load left controls-enabled (0x2f4b7e0) set at arming; release its spurious +1 if slot 1 starts walking.
    pub load_enabled: Flag,
    /// Detected episodes.
    pub stale_episodes: AtomicI64,
    /// Passes that met the recovery condition.
    pub stale_passes: AtomicI64,
    /// Passes of another player's talk in which such holds did not take the walking keys.
    pub stale_kept: AtomicI64,
    /// Passes on foot beside a seat of player 1's that X4's count does not hold.
    pub seat_bare: AtomicI64,
    /// Manual requests received by Lua.
    pub unstuck_calls: AtomicI64,
    /// SPACE edges not recorded as this client's own.
    pub k1_ignored: AtomicI64,
    /// Passes after which X4's requested bytes differed.
    pub k1_fixed: AtomicI64,
    /// Controls-enabled bytes put right.
    pub k1_enabled: AtomicI64,
    /// Contexts-requested bytes turned against an open edge.
    pub k1_turned: AtomicI64,
    /// Refreshes without the canonical player's eject count.
    pub k1_unlocked: AtomicI64,
    /// Refreshes without the canonical player's seat count.
    pub k1_unseated: AtomicI64,
    /// X4's UI first-person off [0] and on [1]; None: left to X4 (unpinned or faulted).
    pub fp_ui: Cell<[Option<PlainFn>; 2]>,
    /// X4's get-up context request; None: left to X4.
    pub getup_request: Cell<Option<PlainFn>>,
    /// X4's context withdraw (input + callbacks, context, requester).
    pub context_withdraw: Cell<Option<WithdrawFn>>,
    /// Get-up contexts requested.
    pub k1_getup_asked: AtomicI64,
    /// Get-up contexts withdrawn.
    pub k1_getup_withdrawn: AtomicI64,
    /// Request sets unreadable (or the request faulted).
    pub k1_getup_unreadable: AtomicI64,
    /// X4's message manager player setter; None: left to X4.
    pub ui_set_player: Cell<Option<SetPlayerFn>>,
    /// Message manager players put back.
    pub k1_manager_fixed: AtomicI64,
    /// Message manager setter faults.
    pub k1_manager_faults: AtomicI64,
    /// X4's undock context routine; None: left to X4.
    pub undock_set: Cell<Option<UndockSetFn>>,
    /// Undock contexts the routine changed.
    pub k1_undock_changed: AtomicI64,
    /// Undock routine faults.
    pub k1_undock_faults: AtomicI64,
    /// Stale undock requests withdrawn.
    pub k1_undock_stale: AtomicI64,
    /// UI first-person flags put right.
    pub k1_ui_fixed: AtomicI64,
    /// UI first-person faults.
    pub k1_ui_faults: AtomicI64,
    /// Context vector entries swapped (this client's own number).
    pub entries: Cell<u32>,
    /// Entries swapped at a later pass (an FPC built during the session).
    pub entries_late: AtomicI64,
}

/// The one state.
pub static STATE: State = State {
    armed: Flag::new(false),
    failed: Flag::new(false),
    installed: Flag::new(false),
    restored: Flag::new(true),
    pins_checked: Cell::new(0),
    on: Flag::new(false),
    local_fp: Cell::new(-1),
    state: Cell::new(FootState::SEATED),
    leave_tick: Cell::new(0),
    transition_tick: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
    context_original: Cell::new(None),
    handler_pointers: Cell::new(NO_HANDLERS),
    edges_local: AtomicI64::new(0),
    edges_recorded: AtomicI64::new(0),
    edges_replayed: AtomicI64::new(0),
    split_local: AtomicI64::new(0),
    split_recorded: AtomicI64::new(0),
    split_replayed: AtomicI64::new(0),
    getups_claimed: AtomicI64::new(0),
    getups_replayed: AtomicI64::new(0),
    walk_passes: AtomicI64::new(0),
    adopted: AtomicI64::new(0),
    kept_seated: AtomicI64::new(0),
    look_site: Cell::new(Address::NULL),
    look_patched: Flag::new(false),
    look_held: AtomicI64::new(0),
    look_scripted: Flag::new(false),
    refused_pick: AtomicI64::new(0),
    aim_off_seat: AtomicI64::new(0),
    frame_hash: Cell::new(0),
    frame_flag: Cell::new(0),
    time_lock: Cell::new(NO_LOCK),
    clock_calls: AtomicI64::new(0),
    posts: AtomicI64::new(0),
    post_leaves: AtomicI64::new(0),
    chair_leaves: AtomicI64::new(0),
    post_player_test: Cell::new(None),
    posts_other: AtomicI64::new(0),
    docks: AtomicI64::new(0),
    ship_docks_test: Cell::new(None),
    docked_starts: AtomicI64::new(0),
    walking_starts: AtomicI64::new(0),
    put_outs: AtomicI64::new(0),
    moved_outs: AtomicI64::new(0),
    script_seat: Flag::new(false),
    fp_refresh: Cell::new(None),
    k1_held: Cell::new(0),
    lua_menus: Cell::new(-1),
    lua_menus_tick: Cell::new(0),
    stale_run: Cell::new(0),
    stale_left: Cell::new(0),
    seat_kind: Cell::new(0),
    seat_in: Flag::new(false),
    stale_on: Flag::new(false),
    unstuck_due: Flag::new(false),
    load_enabled: Flag::new(false),
    stale_episodes: AtomicI64::new(0),
    stale_passes: AtomicI64::new(0),
    stale_kept: AtomicI64::new(0),
    seat_bare: AtomicI64::new(0),
    unstuck_calls: AtomicI64::new(0),
    k1_ignored: AtomicI64::new(0),
    k1_fixed: AtomicI64::new(0),
    k1_enabled: AtomicI64::new(0),
    k1_turned: AtomicI64::new(0),
    k1_unlocked: AtomicI64::new(0),
    k1_unseated: AtomicI64::new(0),
    fp_ui: Cell::new([None, None]),
    getup_request: Cell::new(None),
    context_withdraw: Cell::new(None),
    k1_getup_asked: AtomicI64::new(0),
    k1_getup_withdrawn: AtomicI64::new(0),
    k1_getup_unreadable: AtomicI64::new(0),
    ui_set_player: Cell::new(None),
    k1_manager_fixed: AtomicI64::new(0),
    k1_manager_faults: AtomicI64::new(0),
    undock_set: Cell::new(None),
    k1_undock_changed: AtomicI64::new(0),
    k1_undock_faults: AtomicI64::new(0),
    k1_undock_stale: AtomicI64::new(0),
    k1_ui_fixed: AtomicI64::new(0),
    k1_ui_faults: AtomicI64::new(0),
    entries: Cell::new(0),
    entries_late: AtomicI64::new(0),
};

/// An interlocked counter's step (C's InterlockedIncrement64).
pub fn count(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// A counter as the row reads it.
pub fn n(counter: &AtomicI64) -> i64 {
    counter.load(x4::Ordering::Relaxed)
}
