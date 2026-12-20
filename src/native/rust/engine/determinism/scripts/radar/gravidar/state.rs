//! What Gravidar keeps. The install and its switches are written by the UI thread at boot; the frame counters by
//! MoveWorker; the fixture samples and the keyed counters by the Gravidar thread; failures from every thread
//! (interlocked). The fields under C's names are the ones C neighbours and tests read.
use x4::c::Opaque;
use x4::{Address, AtomicI32, AtomicI64, Cell};

use super::types::{ACTOR_CAPACITY, SampleCells, WATCH_MAX, WATCH_RING, WatchRow};

/// The install and the fixture actors (C's gravidar.h statics).
#[repr(C, align(16))]
pub struct State {
    /// Each fixture actor's last unit apply, by slot (actor - 1); Gravidar thread.
    pub samples: [SampleCells; ACTOR_CAPACITY],
    /// The publish call's 8-byte code word as X4 has it (install).
    pub original_word: Cell<u64>,
    /// The word with the call aimed at thunk slot 704 (install).
    pub patched_word: Cell<u64>,
    /// Gated publishes made (MoveWorker).
    pub frames: Cell<u64>,
    /// Waits that found the worker busy (MoveWorker, UI thread at the boot drain).
    pub waits: Cell<u64>,
    /// Waits that ran out of time.
    pub timeouts: Cell<u64>,
    /// Fixture actors' applies (Gravidar thread).
    pub calls: Cell<u64>,
    /// Failures from every thread (interlocked): a refused apply, an unwound publish or apply.
    pub failures: AtomicI64,
    /// Contact vectors longer than the copy limit (copied truncated).
    pub contacts_truncated: Cell<u64>,
    /// 1 while a gated publish's pass runs (interlocked; read by the Gravidar thread).
    pub in_frame: AtomicI32,
    /// 1 while the publish call goes to the thunk.
    pub installed: Cell<i32>,
    /// 1 while slot 7 of the active unit holds our hook.
    pub unit_installed: Cell<i32>,
    /// 1 when the restore put both back.
    pub restored: Cell<i32>,
    /// 1: fixture actors' applies are keyed (native_gate_radar_rng).
    pub seeded: Cell<i32>,
    /// 1: fixture units' scan times are set at registration (native_gate_radar_initial_refresh).
    pub initial: Cell<i32>,
    /// Per slot: the unit whose times were set (C's void *[ACTOR_CAPACITY]; NULL none).
    pub initialized: Cell<[Opaque; ACTOR_CAPACITY]>,
    /// Per slot: the unit's three scan times before registration, their bits.
    pub initial_before: Cell<[[u64; 3]; ACTOR_CAPACITY]>,
    /// Per slot: the three scan times registration wrote, their bits.
    pub initial_after: Cell<[[u64; 3]; ACTOR_CAPACITY]>,
    /// Units whose times were set.
    pub inits: Cell<u32>,
    /// Hot joiners' units that kept their loaded times.
    pub kept: Cell<u32>,
    /// The radar thread: its clock and word.
    pub thread: ThreadState,
    /// The overlap of the radar pass with the pathing pass.
    pub overlap: OverlapState,
    /// The boot drain and the deferred publish.
    pub boot: BootState,
    /// The keyed applies of every unit.
    pub keys: KeyState,
    /// The contact watch (diagnostic).
    pub watch: WatchState,
}

/// The radar thread's clock and word (C's frame.h statics).
#[repr(C)]
pub struct ThreadState {
    /// 1: every unit apply in a gated frame is keyed (native_gate_gravidar_key_all; interlocked).
    pub key_all: AtomicI32,
    /// 1: the radar thread's game time is synced before each pass (native_gate_gravidar_time_sync; interlocked).
    pub time_sync: AtomicI32,
    /// The radar thread's random word (C's uint64_t *volatile): set by the first keyed apply or the first pass.
    pub rng: Cell<Address>,
    /// The radar thread's X4 TLS block, found once by the thread's name (MoveWorker).
    pub slot: Cell<Address>,
    /// Clocks synced.
    pub time_syncs: Cell<u64>,
    /// Syncs that moved the clock.
    pub time_stale: Cell<u64>,
    /// A later gate copy reset the clock at the start menu.
    pub again_reused: Cell<i32>,
    /// Backward copies accepted on the first sync only.
    pub time_again: Cell<u64>,
    /// No thread found or a clock going back (interlocked).
    pub time_failures: AtomicI64,
    /// 1: the start menu's reset armed the in-place reload's radar clock (native_gate_gravidar_again_zero).
    pub again_armed: Cell<i32>,
    /// The radar thread's X4 TLS block found at that reset (the thread outlives the reload).
    pub again_slot: Cell<Address>,
    /// Clocks kept from the finished session zeroed at the reset.
    pub again_zeroed: Cell<u64>,
    /// Resets that left the clock: the worker still in a pass.
    pub again_busy: Cell<u64>,
    /// The clock found at the last zeroing (ms).
    pub again_clock_ms: Cell<u64>,
    /// Clocks ahead of the world's clamped before the first gated frame.
    pub early_clamped: Cell<u64>,
    /// At the first sync: X4's named threads whose clock is ahead of the world's (diagnostic).
    pub threads_ahead: Cell<u64>,
    /// Their largest lead (ms).
    pub threads_lead_ms: Cell<u64>,
    /// Stale private command-list nodes dropped at the start-menu reset or boot drain.
    pub again_queue_dropped: Cell<u64>,
}

/// The overlap (C's overlap.h statics); MoveWorker.
#[repr(C)]
pub struct OverlapState {
    /// The armed mode (types::overlap; interlocked).
    pub mode: AtomicI32,
    /// 1: a kicked pass not joined yet.
    pub pending: Cell<i32>,
    /// 1: the pass point publishes before the route calculator's first drain (candidate; interlocked).
    pub first: AtomicI32,
    /// Passes kicked.
    pub kicks: Cell<u64>,
    /// Passes joined.
    pub joins: Cell<u64>,
    /// The last join's wait in microseconds.
    pub wait_us: Cell<u64>,
    /// Every join's wait, summed, in microseconds.
    pub sum_wait_us: Cell<u64>,
    /// Joins that found the worker idle already.
    pub idle: Cell<u64>,
}

/// The boot drain and the deferred publish (C's boot.h statics).
#[repr(C)]
pub struct BootState {
    /// Ungated publishes skipped while the load completes (X4's MoveWorker thread).
    pub skipped: Cell<u64>,
    /// Ungated resets let through while the load completes.
    pub resets: Cell<u64>,
    /// Boot drains that found the worker idle (UI thread).
    pub drains: Cell<u64>,
}

/// The keyed applies (C's applies.h statics); Gravidar thread, interlocked.
#[repr(C)]
pub struct KeyState {
    /// Applies keyed by a portable ID.
    pub keyed: AtomicI64,
    /// Applies without a portable ID (natural stream).
    pub unkeyed: AtomicI64,
    /// A second thread word seen, or an unwound keyed apply.
    pub failures: AtomicI64,
    /// Applies keyed by a created ID.
    pub created: AtomicI64,
}

/// The contact watch (C's watch.h statics): armed on the UI thread before the load, written by the Gravidar
/// thread around each keyed apply of a watched unit, read by the Lua rows.
#[repr(C)]
pub struct WatchState {
    /// The watched saved IDs (count of them used).
    pub ids: Cell<[u64; WATCH_MAX]>,
    /// Watched IDs armed (interlocked).
    pub count: AtomicI32,
    /// The last WATCH_RING rows.
    pub ring: Cell<[WatchRow; WATCH_RING]>,
    /// The sets of the apply being watched.
    pub scratch: SampleCells,
    /// 1 while one apply is watched (interlocked; the scratch belongs to it).
    pub busy: AtomicI32,
    /// Rows written (interlocked).
    pub cursor: AtomicI64,
    /// Rows with a failed read (interlocked).
    pub failures: AtomicI64,
    /// Contacts without a portable key (interlocked).
    pub unmapped: AtomicI64,
    /// The tick of the last row.
    pub last_tick: Cell<u64>,
    /// The unit of the last row.
    pub last_unit: Cell<u64>,
    /// The last row's ordinal.
    pub last_ordinal: Cell<u64>,
    /// The watch-set row's buffer (C's function-level static out[6144]).
    pub set_text: Cell<[u8; 6144]>,
}

/// The one state.
pub static STATE: State = State {
    samples: [const { SampleCells::new() }; ACTOR_CAPACITY],
    original_word: Cell::new(0),
    patched_word: Cell::new(0),
    frames: Cell::new(0),
    waits: Cell::new(0),
    timeouts: Cell::new(0),
    calls: Cell::new(0),
    failures: AtomicI64::new(0),
    contacts_truncated: Cell::new(0),
    in_frame: AtomicI32::new(0),
    installed: Cell::new(0),
    unit_installed: Cell::new(0),
    restored: Cell::new(0),
    seeded: Cell::new(0),
    initial: Cell::new(0),
    initialized: Cell::new([Opaque::NULL; ACTOR_CAPACITY]),
    initial_before: Cell::new([[0; 3]; ACTOR_CAPACITY]),
    initial_after: Cell::new([[0; 3]; ACTOR_CAPACITY]),
    inits: Cell::new(0),
    kept: Cell::new(0),
    thread: ThreadState {
        key_all: AtomicI32::new(0),
        time_sync: AtomicI32::new(0),
        rng: Cell::new(Address::NULL),
        slot: Cell::new(Address::NULL),
        time_syncs: Cell::new(0),
        time_stale: Cell::new(0),
        again_reused: Cell::new(0),
        time_again: Cell::new(0),
        time_failures: AtomicI64::new(0),
        again_armed: Cell::new(0),
        again_slot: Cell::new(Address::NULL),
        again_zeroed: Cell::new(0),
        again_busy: Cell::new(0),
        again_clock_ms: Cell::new(0),
        early_clamped: Cell::new(0),
        threads_ahead: Cell::new(0),
        threads_lead_ms: Cell::new(0),
        again_queue_dropped: Cell::new(0),
    },
    overlap: OverlapState {
        mode: AtomicI32::new(0),
        pending: Cell::new(0),
        first: AtomicI32::new(0),
        kicks: Cell::new(0),
        joins: Cell::new(0),
        wait_us: Cell::new(0),
        sum_wait_us: Cell::new(0),
        idle: Cell::new(0),
    },
    boot: BootState { skipped: Cell::new(0), resets: Cell::new(0), drains: Cell::new(0) },
    keys: KeyState {
        keyed: AtomicI64::new(0),
        unkeyed: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        created: AtomicI64::new(0),
    },
    watch: WatchState {
        ids: Cell::new([0; WATCH_MAX]),
        count: AtomicI32::new(0),
        ring: Cell::new([WatchRow::EMPTY; WATCH_RING]),
        scratch: SampleCells::new(),
        busy: AtomicI32::new(0),
        cursor: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        unmapped: AtomicI64::new(0),
        last_tick: Cell::new(0),
        last_unit: Cell::new(0),
        last_ordinal: Cell::new(0),
        set_text: Cell::new([0; 6144]),
    },
};
