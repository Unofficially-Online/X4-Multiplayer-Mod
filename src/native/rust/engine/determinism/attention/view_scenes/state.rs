//! Everything the module keeps: one `State` in C's statics' types, because C tests and region_camera read them by
//! their C names through c_api.rs.
//!
//! Owners: the frame thread makes the scenes and keeps the table at the latch; X4's threads read the table in slot
//! 943's answer (entries publish `sector` last); counters marked "any thread" are atomics. Never a `&mut` into it.
use x4::{Address, AtomicI32, AtomicI64, Cell, Flag};

use super::c_api::{SceneAnchor, SceneCreate, VIEW_POINTS_MAX};
use super::types::*;

/// The module's state (C's vsc_* statics).
#[repr(C, align(16))]
pub struct State {
    /// Tests only: replaces X4's scene constructor.
    pub create_override: Cell<Option<SceneCreate>>,
    /// Tests only: replaces X4's scene anchor call.
    pub anchor_override: Cell<Option<SceneAnchor>>,
    /// Tests only: replaces X4's scene step.
    pub step_override: Cell<Option<SceneStep>>,
    /// Tests only: replaces Zone's slot-943 answer.
    pub zone_override: Cell<Option<ZoneAnswer>>,
    /// Tests only: replaces Highway's slot-943 answer.
    pub highway_override: Cell<Option<ZoneAnswer>>,
    /// The table: B, then the new scenes (frame thread writes; X4's threads read).
    pub entries: [Entry; ENTRIES],
    /// 1 once the scenes exist and slot 943 answers from the table (any thread reads, Interlocked).
    pub active: AtomicI32,
    /// region_camera armed the module (region_camera writes).
    pub armed: Flag,
    /// The scenes are made.
    pub created: Flag,
    /// Slot 943 is ours.
    pub installed: Flag,
    /// Extra scenes stepped.
    pub steps: Cell<u64>,
    /// Anchor calls made.
    pub moves: Cell<u64>,
    /// Anchor calls that rebased (same cluster).
    pub rebases: Cell<u64>,
    /// Sectors given a scene.
    pub assigns: Cell<u64>,
    /// Scenes given back.
    pub releases: Cell<u64>,
    /// Scenes taken again before the grace was over (empty).
    pub early: Cell<u64>,
    /// Latches with a sector left without a scene.
    pub blocked_ticks: Cell<u64>,
    /// Scenes that followed their view point into a new sector.
    pub follows: Cell<u64>,
    /// Latches made before the attention refresh.
    pub pre: Cell<u64>,
    /// Scenes made after the first frame, when every one was held or rested.
    pub grown: Cell<u64>,
    /// Scenes that went back to the sector they still rested from.
    pub returns: Cell<u64>,
    /// New scenes that put their bodies right in their first real step (X4MP_SCENE_SYNC).
    pub synced: Cell<u64>,
    /// New scenes whose memory had that byte set by chance: this PC's own number.
    pub sync_found: Cell<u64>,
    /// X4LS_SCENE_SPARE: a scene that is free for every player who moves away.
    pub spare_on: Flag,
    /// Scene A while pinned to a sector view point 1 left (sector NULL: X4's own).
    pub a: Entry,
    /// A pinned.
    pub pins: Cell<u64>,
    /// A given back to X4.
    pub unpins: Cell<u64>,
    /// Table scenes made in slot 943's answer.
    pub lazy: Cell<u64>,
    /// View point 1 kept a table scene.
    pub keeps: Cell<u64>,
    /// X4's anchor calls for A skipped.
    pub anchor_skips: Cell<u64>,
    /// X4's scoped answers put right: home.
    pub scoped_home: Cell<u64>,
    /// X4's scoped answers put right: other.
    pub scoped_other: Cell<u64>,
    /// 1 'latch' (all managed scenes), 0 'native' (X4's camera call).
    pub anchor_latch: Flag,
    /// Camera anchor calls suppressed for A in latch mode.
    pub anchor_camera: Cell<u64>,
    /// A moved to view point 1's zone at the latch.
    pub anchor_home: Cell<u64>,
    /// Camera moves suppressed on a table scene, including during its release grace period.
    pub table_camera: Cell<u64>,
    /// Last issued step at which a local camera tried to move a table scene.
    pub table_camera_tick: Cell<u64>,
    /// native_gate_teleport_arrival_scene: a teleport's arrival makes its sector's table scene at once.
    pub arrival_on: Flag,
    /// A teleport's arrival room until the next latch (NULL none).
    pub arrival_room: Cell<Address>,
    /// The arriving slot's view index.
    pub arrival_view: Cell<u32>,
    /// Arrivals noted.
    pub arrivals: Cell<u64>,
    /// Table scenes made for an arrival.
    pub arrival_made: Cell<u64>,
    /// X4LS_SCENE_A_KEEP: A's own sector keeps A (on unless "0"; read when the scenes are made).
    pub a_keep_on: Flag,
    /// Slot-943 answers kept on A by it.
    pub a_keeps: Cell<u64>,
    /// A pinned at the latch.
    pub pins_latch: Cell<u64>,
    /// A pinned at slot 943's question.
    pub pins_ask: Cell<u64>,
    /// A moved at slot 943's question.
    pub anchor_ask: Cell<u64>,
    /// Table scenes made where X4 answered B.
    pub lazy_b: Cell<u64>,
    /// Table scenes made where X4 answered none.
    pub lazy_none: Cell<u64>,
    /// Walking characters moved to their scene (any thread, Interlocked).
    pub fpc_moved: AtomicI64,
    /// Walking characters left: an inner body (any thread).
    pub fpc_inner: AtomicI64,
    /// Walking characters without a readable scene (any thread).
    pub fpc_none: AtomicI64,
    /// The entry that served each view point's sector at the last latch (-1 none).
    pub view_entry: Cell<[i32; VIEW_POINTS_MAX]>,
    /// The runtime ID of that view point.
    pub view_id: Cell<[u64; VIEW_POINTS_MAX]>,
    /// Sectors left without a scene at the last latch.
    pub blocked_now: Cell<u32>,
    /// The diagnostic ask rows (frame thread writes; the Lua probe reads).
    pub asks: Cell<[Ask; ASK_ROWS]>,
    /// Rows noted.
    pub ask_count: Cell<u32>,
    /// Rows read by the probe.
    pub ask_read: Cell<u32>,
}

/// The one instance.
pub static STATE: State = State {
    create_override: Cell::new(None),
    anchor_override: Cell::new(None),
    step_override: Cell::new(None),
    zone_override: Cell::new(None),
    highway_override: Cell::new(None),
    entries: [const { Entry::empty() }; ENTRIES],
    active: AtomicI32::new(0),
    armed: Flag::new(false),
    created: Flag::new(false),
    installed: Flag::new(false),
    steps: Cell::new(0),
    moves: Cell::new(0),
    rebases: Cell::new(0),
    assigns: Cell::new(0),
    releases: Cell::new(0),
    early: Cell::new(0),
    blocked_ticks: Cell::new(0),
    follows: Cell::new(0),
    pre: Cell::new(0),
    grown: Cell::new(0),
    returns: Cell::new(0),
    synced: Cell::new(0),
    sync_found: Cell::new(0),
    spare_on: Flag::new(true),
    a: Entry::empty(),
    pins: Cell::new(0),
    unpins: Cell::new(0),
    lazy: Cell::new(0),
    keeps: Cell::new(0),
    anchor_skips: Cell::new(0),
    scoped_home: Cell::new(0),
    scoped_other: Cell::new(0),
    anchor_latch: Flag::new(true),
    anchor_camera: Cell::new(0),
    anchor_home: Cell::new(0),
    table_camera: Cell::new(0),
    table_camera_tick: Cell::new(0),
    arrival_on: Flag::new(true),
    arrival_room: Cell::new(Address::NULL),
    arrival_view: Cell::new(0),
    arrivals: Cell::new(0),
    arrival_made: Cell::new(0),
    a_keep_on: Flag::new(true),
    a_keeps: Cell::new(0),
    pins_latch: Cell::new(0),
    pins_ask: Cell::new(0),
    anchor_ask: Cell::new(0),
    lazy_b: Cell::new(0),
    lazy_none: Cell::new(0),
    fpc_moved: AtomicI64::new(0),
    fpc_inner: AtomicI64::new(0),
    fpc_none: AtomicI64::new(0),
    view_entry: Cell::new([0; VIEW_POINTS_MAX]),
    view_id: Cell::new([0; VIEW_POINTS_MAX]),
    blocked_now: Cell::new(0),
    asks: Cell::new([Ask::EMPTY; ASK_ROWS]),
    ask_count: Cell::new(0),
    ask_read: Cell::new(0),
};
