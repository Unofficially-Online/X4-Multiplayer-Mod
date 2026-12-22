//! What path transforms keeps. Arming, the window and the options are set on the UI thread before the frames;
//! the counters and the ring by any pathing thread (interlocked); the gate table under its lock.
use x4::patch::CodePage;
use x4::sync::SrwLock;
use x4::{Address, AtomicI32, AtomicI64, CText, Cell, Flag, OwnCells};

use super::c_api::{BankPointer, GtrNative, HierNative, WalkNative};
use super::types::{GATES, GateCells, Mode, PAGE_BYTES, RING, RowCells, SITES};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// What the C tests replace (all empty in the game).
    pub tests: TestHooks,
    /// The mode armed (UI thread at arming).
    pub mode: Cell<Mode>,
    /// The sites are ours (UI thread at arming and restore).
    pub installed: Flag,
    /// Every site went back to X4's call (UI thread at restore).
    pub restored: Flag,
    /// A bit per site whose call is ours (UI thread; fp_patch_view reads it from any thread).
    pub done: Cell<u32>,
    /// A bit per AvoidanceCacheRefresh inline live-parent walk hop that is ours.
    pub avoid_walks_done: Cell<u32>,
    /// The sites divert only while this is 1; the restore clears it first (C's volatile LONG).
    pub active: AtomicI32,
    /// The stubs' page near the image, allocated once at the first arming, never freed by the module.
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// Where arming or the last failure stopped, for the status row (also written by pathing threads).
    pub stage: Cell<CText>,
    /// The counters of the calls (interlocked).
    pub counts: Counts,
    /// The pass time of the last composed call (pathing threads, plain).
    pub last_time: Cell<f64>,
    /// The row window and the row options (UI thread before arming).
    pub rows: RowOptions,
    /// The ring of rows, allocated at the first arming (C tests put their own in).
    pub ring: Cell<Option<OwnCells<RowCells, RING>>>,
    /// The dock gate table.
    pub gates: Gates,
}

/// What the C tests replace: X4's three functions, the calling thread's TLS block and the two banks.
#[repr(C)]
pub struct TestHooks {
    /// Replaces X4's pathing hierarchy walk.
    pub walk_native: Cell<WalkNative>,
    /// Replaces X4's hierarchy transform.
    pub hier_native: Cell<HierNative>,
    /// Replaces X4's GetTransformRelativeTo.
    pub gtr_native: Cell<GtrNative>,
    /// The calling thread's TLS block.
    pub tls: Cell<Address>,
    /// The published bank index.
    pub bank: Cell<BankPointer>,
    /// The pathing read bank.
    pub read_bank: Cell<BankPointer>,
}

/// The counters of the calls (interlocked, any pathing thread); `tick_rows` is reset every gate tick.
#[repr(C)]
pub struct Counts {
    /// Calls per site.
    pub site_calls: [AtomicI64; SITES],
    /// Calls outside a joined pass.
    pub outside: AtomicI64,
    /// Flagged, empty or self calls.
    pub trivial: AtomicI64,
    /// Spans of spaces left to X4 ('sim').
    pub spaces: AtomicI64,
    /// Calls whose result was replaced.
    pub diverted: AtomicI64,
    /// Composed calls whose chain held an object.
    pub objects: AtomicI64,
    /// Chains with a NavigationController.
    pub nav: AtomicI64,
    /// Calls where b is not a live ancestor of a.
    pub not_ancestor: AtomicI64,
    /// Compared calls whose results differed.
    pub differs: AtomicI64,
    /// Failed compositions and changed sites (stops the gate).
    pub failures: AtomicI64,
    /// Rows written.
    pub rows: AtomicI64,
    /// Rows dropped over the tick's limit.
    pub dropped: AtomicI64,
    /// Rows asked for in this tick.
    pub tick_rows: AtomicI64,
    /// Dock calls whose chain held an Agent's object.
    pub dock_agents: AtomicI64,
    /// Sibling compositions.
    pub siblings: AtomicI64,
    /// Calls whose live and published parents were compared ('observe').
    pub parent_calls: AtomicI64,
    /// Of those, with a published parent other than the live one.
    pub parent_differs: AtomicI64,
}

/// The row window and the row options (UI thread before arming).
#[repr(C)]
pub struct RowOptions {
    /// First tick of the window.
    pub window_from: Cell<u64>,
    /// Last tick of the window (0: none).
    pub window_to: Cell<u64>,
    /// The window also rows every call left to the published view caches.
    pub window_all: Flag,
    /// Dock rows, dock gate rows, and every row names its ship.
    pub dock_rows: Flag,
}

/// The dock gate table: ships keyed by address, linear probing.
#[repr(C)]
pub struct Gates {
    /// The table, allocated at the dock rows' arming.
    pub table: Cell<Option<OwnCells<GateCells, GATES>>>,
    /// Ships held.
    pub count: Cell<u32>,
    /// Ships not kept: the table was full.
    pub full: Cell<u64>,
    /// Taken by the Steering updates and the gate tick's sweep.
    pub lock: SrwLock,
}

/// The one state.
pub static STATE: State = State {
    tests: TestHooks {
        walk_native: Cell::new(None),
        hier_native: Cell::new(None),
        gtr_native: Cell::new(None),
        tls: Cell::new(Address::NULL),
        bank: Cell::new(super::c_api::NO_BANK),
        read_bank: Cell::new(super::c_api::NO_BANK),
    },
    mode: Cell::new(Mode::OFF),
    installed: Flag::new(false),
    restored: Flag::new(false),
    done: Cell::new(0),
    avoid_walks_done: Cell::new(0),
    active: AtomicI32::new(0),
    page: Cell::new(None),
    stage: Cell::new(CText::of(c"idle")),
    counts: Counts {
        site_calls: [const { AtomicI64::new(0) }; SITES],
        outside: AtomicI64::new(0),
        trivial: AtomicI64::new(0),
        spaces: AtomicI64::new(0),
        diverted: AtomicI64::new(0),
        objects: AtomicI64::new(0),
        nav: AtomicI64::new(0),
        not_ancestor: AtomicI64::new(0),
        differs: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        rows: AtomicI64::new(0),
        dropped: AtomicI64::new(0),
        tick_rows: AtomicI64::new(0),
        dock_agents: AtomicI64::new(0),
        siblings: AtomicI64::new(0),
        parent_calls: AtomicI64::new(0),
        parent_differs: AtomicI64::new(0),
    },
    last_time: Cell::new(0.0),
    rows: RowOptions {
        window_from: Cell::new(0),
        window_to: Cell::new(0),
        window_all: Flag::new(false),
        dock_rows: Flag::new(false),
    },
    ring: Cell::new(None),
    gates: Gates { table: Cell::new(None), count: Cell::new(0), full: Cell::new(0), lock: SrwLock::new() },
};

/// The stage of arming or of the last failure (C's `ptf_stage = "..."`).
pub fn stage_set(stage: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(stage));
}
