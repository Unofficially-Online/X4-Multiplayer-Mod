//! Shared hook state for the UI thread, the phase drains and the calculator thread.
use x4::thread::Handle;
use x4::{Address, AtomicI32, AtomicI64, CText, Cell, Flag};

use super::c_api::{ENTRY_RVAS, Queues};
use super::types::{DRAIN_MS, ENTRIES, ENTRY_BYTES, ORIGINAL, PHASE_WAIT_MS};

/// The bytes of an entry's head pin (the facts' 256).
pub const PIN_BODY: usize = 256;

/// The spline phase's state (one instance, `STATE`).
#[repr(C, align(16))]
pub struct State {
    /// The entries jump to our stubs (UI thread installs, the gate thread restores).
    pub installed: Flag,
    /// The last restore put X4's entries back.
    pub restored: Flag,
    /// Our page near the entries (allocated once, never freed; the tests set their own).
    pub page: Cell<Address>,
    /// 1 from the start of an install until a restore: the gate's copy helpers read it on any thread.
    pub any: AtomicI32,
    /// Inside the gated frame's original FrameTick (core/gate.c sets it).
    pub frame_open: AtomicI32,
    /// The gated frame's start (QPC; core/gate.c sets it).
    pub frame_qpc: AtomicI64,
    /// QueryPerformanceFrequency, taken at the install.
    pub qpc_hz: Cell<i64>,
    /// The phase: its event, bounds, queues and counts.
    pub phase: Phase,
    /// The passengers' windows, counts and stage.
    pub watch: Watch,
    /// The drain in progress (the calculator writes, the gate thread reads after the drain).
    pub drain: Drain,
    /// Route obstacle canonicalization counts.
    pub obs: Obstacles,
    /// The calculator queues' locks, counts and deques (set at the install; the tests set their own).
    pub queues: Queues,
    /// The test delay: ms slept at a job's entry (interlocked), and how many jobs slept.
    pub delay_ms: AtomicI32,
    /// Jobs the test delay held.
    pub delayed: AtomicI64,
    /// X4's first bytes of both entries (C's scw_original; the tests compare with it).
    pub original: Cell<[u8; ENTRY_BYTES]>,
    /// The two entries' 9.00 RVAs (C's scw_entries; the kept C part reads them).
    pub entries: Cell<[u32; ENTRIES]>,
    /// The copy a head pin is hashed from (UI thread; C's static body in scw_pins).
    pub pin_body: Cell<[u8; PIN_BODY]>,
}

/// The phase: the main thread opens its event while it drains; the calculator waits for it.
#[repr(C)]
pub struct Phase {
    /// The manual-reset event (created once at the first arming; the tests make their own).
    pub event: Cell<Option<Handle>>,
    /// A drain's bound in ms (the tests shorten it).
    pub drain_ms: Cell<u32>,
    /// A held job's bound in ms (the tests shorten it).
    pub hold_ms: Cell<u32>,
    /// Drains with a job in a queue.
    pub drains: AtomicI64,
    /// Jobs run inside drains.
    pub jobs: AtomicI64,
    /// Jobs held at an entry.
    pub held: AtomicI64,
    /// Held jobs that ran after the bound.
    pub timeouts: AtomicI64,
    /// The longest drain in microseconds.
    pub max_us: AtomicI64,
    /// Steering jobs run.
    pub steer_calls: AtomicI64,
    /// Steering jobs that arrived with the phase closed.
    pub steer_held: AtomicI64,
}

/// The passengers' state: the SPLINE_CALC window, the hooks' counts and stage, the route queue watch's deques and
/// window, the calculator's parking, the transform watch.
#[repr(C)]
pub struct Watch {
    /// Route jobs run.
    pub calls: AtomicI64,
    /// Route jobs run inside the gated frame.
    pub in_frame_calls: AtomicI64,
    /// Failures (the tick check stops the gate on any).
    pub failures: AtomicI64,
    /// What happened last: a stage or the failure's name.
    pub stage: Cell<CText>,
}

/// The drain in progress: counts, sums, maxima and the hash of the jobs run, by queue.
#[repr(C)]
pub struct Drain {
    /// Route jobs' microseconds since arming.
    pub route_us_sum: AtomicI64,
    /// Steering jobs' microseconds since arming.
    pub steer_us_sum: AtomicI64,
    /// The longest route job since arming.
    pub route_us_max: AtomicI64,
    /// The longest steering job since arming.
    pub steer_us_max: AtomicI64,
}

/// Route obstacle canonicalization counts.
#[repr(C)]
pub struct Obstacles {
    /// Route obstacle vectors with >= 2 elements inspected for canonical ordering.
    pub sorted: AtomicI64,
    /// Route obstacle vectors whose elements were actually reordered in place.
    pub reordered: AtomicI64,
}

/// The one instance.
pub static STATE: State = State {
    installed: Flag::new(false),
    restored: Flag::new(false),
    page: Cell::new(Address::NULL),
    any: AtomicI32::new(0),
    frame_open: AtomicI32::new(0),
    frame_qpc: AtomicI64::new(0),
    qpc_hz: Cell::new(0),
    phase: Phase {
        event: Cell::new(None),
        drain_ms: Cell::new(DRAIN_MS),
        hold_ms: Cell::new(PHASE_WAIT_MS),
        drains: AtomicI64::new(0),
        jobs: AtomicI64::new(0),
        held: AtomicI64::new(0),
        timeouts: AtomicI64::new(0),
        max_us: AtomicI64::new(0),
        steer_calls: AtomicI64::new(0),
        steer_held: AtomicI64::new(0),
    },
    watch: Watch {
        calls: AtomicI64::new(0),
        in_frame_calls: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        stage: Cell::new(CText::of(c"idle")),
    },
    drain: Drain {
        route_us_sum: AtomicI64::new(0),
        steer_us_sum: AtomicI64::new(0),
        route_us_max: AtomicI64::new(0),
        steer_us_max: AtomicI64::new(0),
    },
    obs: Obstacles { sorted: AtomicI64::new(0), reordered: AtomicI64::new(0) },
    queues: Queues::new(),
    delay_ms: AtomicI32::new(0),
    delayed: AtomicI64::new(0),
    original: Cell::new(ORIGINAL),
    entries: Cell::new(ENTRY_RVAS),
    pin_body: Cell::new([0; PIN_BODY]),
};
