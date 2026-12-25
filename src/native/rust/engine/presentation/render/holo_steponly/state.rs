//! What the module keeps: the swap, the mode, per holo map the tick and time it was last prepared, and the counters.
//! The hook runs on the frame thread (slot 10, the MoveWorker, also for the midstep and render-only frames); the
//! install, check and restore on the gate's thread: everything is atomic.
use x4::{AtomicI32, AtomicI64, AtomicU32, AtomicU64, CText, Cell};

use super::types::{DEFAULT_HUD_STRIDE, DEFAULT_MAP_STRIDE, KINDS, MAP_STRIDE_AUTO, MAPS};

/// One tracked holo map: its address, the gate tick and QPC of its last preparation.
pub struct Map {
    /// The holo map (0: free).
    pub at: AtomicU64,
    /// gate::tick() at its last preparation.
    pub tick: AtomicU64,
    /// QPC at its last preparation.
    pub qpc: AtomicI64,
}

/// One behaviour kind: its vtable's 9.00 RVA, calls prepared / skipped and the QPC ticks spent preparing.
pub struct Kind {
    /// The behaviour's vtable RVA (0: free).
    pub vt: AtomicU32,
    /// Preparations run.
    pub drawn: AtomicU64,
    /// Preparations skipped.
    pub skipped: AtomicU64,
    /// QPC ticks inside X4's preparation.
    pub ticks: AtomicU64,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// 1 while our wrapper stands in the vtable.
    pub installed: AtomicI32,
    /// 1 after a clean restore.
    pub restored: AtomicI32,
    /// The mode (types.rs).
    pub mode: AtomicU32,
    /// Checks that found the entry changed (then the gate stops: stop_due).
    pub failures: AtomicU64,
    /// QPC ticks per ms.
    pub per_ms: AtomicI64,
    /// The tracked holo maps.
    pub maps: [Map; MAPS],
    /// The behaviour kinds.
    pub kinds: [Kind; KINDS],
    /// Preparations of a holo map with no free table entry (always drawn).
    pub untracked: AtomicU64,
    /// Preparations kept because the camera is a map menu's (mode 1).
    pub map_kept: AtomicU64,
    /// Preparations forced by the floor.
    pub floor: AtomicU64,
    /// HUD holo-map step stride (`X4MP_HOLO_HUD_STRIDE`, default 2).
    pub hud_stride: AtomicU64,
    /// Configured map holo-map stride (`X4MP_HOLO_MAP_STRIDE`: `MAP_STRIDE_AUTO`, `0` legacy, or `1..=16`).
    pub map_stride_cfg: AtomicU64,
    /// Last effective map holo-map stride applied (reported as `mstride=` in status telemetry).
    pub map_stride_now: AtomicU64,
    /// Duration (us) of the most recent map holo-map preparation (drives adaptive escalation).
    pub last_map_draw_us: AtomicU64,
    /// Previous gate tick observed for client-local step-interval estimation.
    pub last_step_tick: AtomicU64,
    /// QPC timestamp corresponding to `last_step_tick`.
    pub last_step_qpc: AtomicI64,
    /// Smoothed client-local step duration in microseconds (0 until two ticks are observed).
    pub step_us: AtomicU64,
    /// The stage ("idle", "state", "entry", "swap", "armed", "entry_changed", "restored", "restore_foreign").
    pub stage: Cell<CText>,
}

/// An empty tracked holo map.
#[allow(clippy::declare_interior_mutable_const)]
const MAP: Map = Map { at: AtomicU64::new(0), tick: AtomicU64::new(0), qpc: AtomicI64::new(0) };
/// An empty kind.
#[allow(clippy::declare_interior_mutable_const)]
const KIND: Kind = Kind {
    vt: AtomicU32::new(0),
    drawn: AtomicU64::new(0),
    skipped: AtomicU64::new(0),
    ticks: AtomicU64::new(0),
};

/// The one state.
pub static STATE: State = State {
    installed: AtomicI32::new(0),
    restored: AtomicI32::new(0),
    mode: AtomicU32::new(0),
    failures: AtomicU64::new(0),
    per_ms: AtomicI64::new(0),
    maps: [MAP; MAPS],
    kinds: [KIND; KINDS],
    untracked: AtomicU64::new(0),
    map_kept: AtomicU64::new(0),
    floor: AtomicU64::new(0),
    hud_stride: AtomicU64::new(DEFAULT_HUD_STRIDE),
    map_stride_cfg: AtomicU64::new(MAP_STRIDE_AUTO),
    map_stride_now: AtomicU64::new(DEFAULT_MAP_STRIDE),
    last_map_draw_us: AtomicU64::new(0),
    last_step_tick: AtomicU64::new(0),
    last_step_qpc: AtomicI64::new(0),
    step_us: AtomicU64::new(0),
    stage: Cell::new(CText::of(c"idle")),
};
