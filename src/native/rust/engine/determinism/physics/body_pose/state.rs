//! What body pose keeps. Arming and restore run on the UI thread before the frames and at the stop; the counters
//! and the ring are written by any thread X4 calls the sites on (interlocked).
use x4::patch::CodePage;
use x4::{Address, AtomicI32, AtomicI64, CText, Cell, Flag, OwnCells};

use super::c_api::{GtrNative, HierNative};
use super::types::{
    ACTIVE_BYTES, ACTIVE_ORIGINAL, ACTIVE_PATCHED, Mode, PAGE_BYTES, REFS_ORIGINAL, REFS_PATCHED, RING,
    RowCells, SITES,
};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// What the C tests replace (all empty in the game).
    pub tests: TestHooks,
    /// The view word test's two forms (C's const tables; the tests read them).
    pub active_bytes: ActiveBytes,
    /// The mode armed (UI thread at arming).
    pub mode: Cell<Mode>,
    /// The sites are ours (UI thread at arming and restore).
    pub installed: Flag,
    /// Every site went back to X4's call (UI thread at restore).
    pub restored: Flag,
    /// Every site is swapped, so the original-byte view covers them (UI thread; any thread reads it).
    pub done: Flag,
    /// The view word test is ours too (UI thread; any thread reads it).
    pub active_done: Flag,
    /// The sites divert only while this is 1; the restore clears it first (C's volatile LONG).
    pub active: AtomicI32,
    /// Pathing's two view word tests' two forms (C's const tables; the tests read them).
    pub refs_bytes: ActiveBytes,
    /// native_gate_body_pose_refs: 'sim' swaps pathing's two view word tests too (gate.body_pose_refs, before
    /// the arm).
    pub refs: Flag,
    /// Both pathing tests are ours, so the original-byte view covers them (UI thread; any thread reads it).
    pub refs_done: Flag,
    /// NavigationController::vfunc33 inline fixes (live zone walk + collision layer) are ours.
    pub nav_done: Flag,
    /// The stubs' page near the image, allocated once at the first arming, never freed by the module.
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// Where arming or the last failure stopped, for the status row (also written by the calling threads).
    pub stage: Cell<CText>,
    /// The counters of the calls (interlocked).
    pub counts: Counts,
    /// The game time of the last composed call (MoveWorker, plain).
    pub last_time: Cell<f64>,
    /// The ring of rows, allocated at the first arming (C tests put their own in).
    pub ring: Cell<Option<OwnCells<RowCells, RING>>>,
}

/// What the C tests replace: X4's two transforms and the calling thread's TLS block.
#[repr(C)]
pub struct TestHooks {
    /// Replaces X4's hierarchy transform (GetWorldTransform).
    pub hier_native: Cell<HierNative>,
    /// Replaces X4's GetTransformRelativeTo.
    pub gtr_native: Cell<GtrNative>,
    /// The calling thread's TLS block.
    pub tls: Cell<Address>,
}

/// A view word test's bytes after its opcode: X4's and ours (constant).
#[repr(C)]
pub struct ActiveBytes {
    /// X4's: the published bank's flags word.
    pub original: Cell<[u8; ACTIVE_BYTES]>,
    /// Ours: the live in-universe byte.
    pub patched: Cell<[u8; ACTIVE_BYTES]>,
}

/// The counters of the calls (interlocked, any thread); `tick_rows` is reset every gate tick.
#[repr(C)]
pub struct Counts {
    /// Calls of the three sites.
    pub calls: AtomicI64,
    /// Calls outside an admitted step (or not armed): X4's pose.
    pub outside: AtomicI64,
    /// Flagged, empty or self calls: X4's pose.
    pub trivial: AtomicI64,
    /// Calls off the MoveWorker: X4's pose.
    pub other: AtomicI64,
    /// Calls whose pose became the simulation's.
    pub diverted: AtomicI64,
    /// Calls whose two poses differed.
    pub differs: AtomicI64,
    /// Failures (TLS time, composition, a changed site): the gate stops.
    pub failures: AtomicI64,
    /// Rows written since arming.
    pub rows: AtomicI64,
    /// Rows dropped over the tick's budget.
    pub dropped: AtomicI64,
    /// Rows asked for this tick.
    pub tick_rows: AtomicI64,
    /// The npc site's published active bit disagreeing with the live byte.
    pub active_differs: AtomicI64,
    /// Diverted calls per site.
    pub site_diverted: [AtomicI64; SITES],
    /// Differing calls per site.
    pub site_differs: [AtomicI64; SITES],
}

/// The state.
pub static STATE: State = State {
    tests: TestHooks {
        hier_native: Cell::new(None),
        gtr_native: Cell::new(None),
        tls: Cell::new(Address::NULL),
    },
    active_bytes: ActiveBytes { original: Cell::new(ACTIVE_ORIGINAL), patched: Cell::new(ACTIVE_PATCHED) },
    mode: Cell::new(Mode::OFF),
    installed: Flag::new(false),
    restored: Flag::new(false),
    done: Flag::new(false),
    active_done: Flag::new(false),
    active: AtomicI32::new(0),
    refs_bytes: ActiveBytes { original: Cell::new(REFS_ORIGINAL), patched: Cell::new(REFS_PATCHED) },
    refs: Flag::new(false),
    refs_done: Flag::new(false),
    nav_done: Flag::new(false),
    page: Cell::new(None),
    stage: Cell::new(CText::of(c"idle")),
    counts: Counts {
        calls: AtomicI64::new(0),
        outside: AtomicI64::new(0),
        trivial: AtomicI64::new(0),
        other: AtomicI64::new(0),
        diverted: AtomicI64::new(0),
        differs: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        rows: AtomicI64::new(0),
        dropped: AtomicI64::new(0),
        tick_rows: AtomicI64::new(0),
        active_differs: AtomicI64::new(0),
        site_diverted: [const { AtomicI64::new(0) }; SITES],
        site_differs: [const { AtomicI64::new(0) }; SITES],
    },
    last_time: Cell::new(0.0),
    ring: Cell::new(None),
};

/// Set the stage the status row shows.
pub fn stage_set(stage: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(stage));
}
