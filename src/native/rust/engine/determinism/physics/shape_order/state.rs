//! What shape order keeps. Armed, checked and restored on the UI thread (the MoveWorker), which also runs X4's
//! apply and steps through the hooks; the step watch's thread reads the hang base and the waiting key; the tests
//! write the switches and counters.
use x4::c::Opaque;
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::c_api::call_of;
use super::types::{CALL_ADD, CALL_MESH_REQUEST, CALL_NOTIFY, CALL_PREPASS, CALL_REMOVE, CALL_SHAPE_REQUEST};
use super::types::{CALLS, Call, MoveRow, OFF, PIN_COPY, RING, Removal, SCENES, SEEN, TYPES};

/// Shape order's state (one instance, `STATE`).
#[repr(C, align(16))]
pub struct State {
    /// The calls are patched (UI thread; the tests set it).
    pub installed: Flag,
    /// The last restore put X4's calls back.
    pub restored: Flag,
    /// The armed mode: OFF, PLACE, WAIT or SYNC.
    pub mode: Cell<i32>,
    /// Bit i: call i holds our stub's displacement.
    pub done: Cell<u32>,
    /// The page of the six stubs (allocated once near the calls, never freed).
    pub stubs: Cell<Address>,
    /// The patched calls (the facts' RVAs; the tests read them).
    pub calls: Cell<[Call; CALLS]>,
    /// The removal waiting for its append (MoveWorker).
    pub current: Cell<Removal>,
    /// The moved children's rows (MoveWorker writes, Lua reads).
    pub ring: Cell<[MoveRow; RING]>,
    /// Rows ever written (interlocked).
    pub rows: AtomicI64,
    /// Failures since arming (interlocked; the tick check stops the gate on any).
    pub failures: AtomicI64,
    /// What happened last: a stage or the failure's name.
    pub stage: Cell<CText>,
    /// The counters of the hooks (MoveWorker).
    pub counts: Counts,
    /// The scenes the session's first step synced (MoveWorker).
    pub scenes: Scenes,
    /// The files the builder asked for, and keep (MoveWorker).
    pub files: Files,
    /// The step watch's look at the asset loader.
    pub hang: Hang,
    /// The copy a pin is hashed from (UI thread).
    pub pin_copy: Cell<[u8; PIN_COPY]>,
}

/// The counters of the hooks, all written by the MoveWorker.
#[repr(C)]
pub struct Counts {
    /// Stand-ins removed while ready.
    pub removals: Cell<u64>,
    /// Children moved back to their stand-in's index.
    pub moves: Cell<u64>,
    /// Appends with no removal before them.
    pub appends: Cell<u64>,
    /// Calls that passed natively (not ready).
    pub native: Cell<u64>,
    /// The frame of the last move (u64::MAX: none since arming).
    pub tick: Cell<u64>,
    /// Moves in that frame.
    pub frame_moves: Cell<u64>,
    /// Pre-passes that waited.
    pub waits: Cell<u64>,
    /// Pre-passes repeated while waiting.
    pub wait_passes: Cell<u64>,
    /// Microseconds waited in pre-passes.
    pub wait_us: Cell<u64>,
    /// The longest pre-pass wait in microseconds.
    pub wait_max_us: Cell<u64>,
    /// Requests waiting when the last wait began.
    pub last_pending: Cell<u64>,
    /// The most files a pre-pass did not wait for, because X4 could not read them.
    pub given_up: Cell<u64>,
    /// The key of one of them.
    pub given_up_file: Cell<u64>,
    /// Waits ended by the time limit.
    pub late: Cell<u64>,
    /// The key of the file the last of them waited for.
    pub late_file: Cell<u64>,
    /// That key while the loader is not through with the file: no step waits meanwhile (0: none).
    pub behind_file: Cell<u64>,
    /// File lookups seen in synchronous frames.
    pub requests: Cell<u64>,
    /// Lookups whose file was cached.
    pub cached_hits: Cell<u64>,
    /// Files loaded synchronously and found in the cache after.
    pub loads: Cell<u64>,
    /// Microseconds spent in synchronous loads.
    pub load_us: Cell<u64>,
    /// The longest synchronous load in microseconds.
    pub load_max_us: Cell<u64>,
    /// Lookups of X4's invalid handle passed to the original.
    pub passed: Cell<u64>,
    /// Lookups of the null key that used the description's second key.
    pub alt_keys: Cell<u64>,
    /// NotifyShapeChanged calls raised to new mass properties.
    pub mass_forced: Cell<u64>,
    /// Lookups whose asset was loaded but not in the cache.
    pub resident: Cell<u64>,
    /// Collision loads issued on the requesting thread.
    pub direct: Cell<u64>,
    /// Lookups of a key GetAssetIntern rejects.
    pub invalid: Cell<u64>,
    /// Synchronous loads after which the file was still not cached.
    pub unloaded: Cell<u64>,
    /// Moves in boot frames.
    pub boot_moves: Cell<u64>,
    /// Mass requests raised in boot frames.
    pub boot_forced: Cell<u64>,
    /// Synchronous loads in boot frames.
    pub boot_loads: Cell<u64>,
    /// Boot-frame lookups while X4 itself loaded synchronously.
    pub boot_native: Cell<u64>,
}

/// The session's first step: each scene once told to sync its bodies.
#[repr(C)]
pub struct Scenes {
    /// The scenes told so far.
    pub seen: Cell<[Opaque; SCENES]>,
    /// How many of `seen` are used.
    pub count: Cell<u32>,
    /// Scenes told.
    pub syncs: Cell<u64>,
    /// The frame of the session's first admitted pre-pass.
    pub sync_tick: Cell<u64>,
    /// `sync_tick` is set.
    pub sync_tick_set: Flag,
}

/// The set of files the builder asked for (open addressing), keep and their counters.
#[repr(C)]
pub struct Files {
    /// Keep holds one reference on each file asked for (UI thread sets it).
    pub keep_on: Flag,
    /// The set's entries (0: empty).
    pub seen: Cell<[u64; SEEN]>,
    /// Each entry's flags: ASKED, HELD.
    pub seen_flags: Cell<[u8; SEEN]>,
    /// Distinct files in the set.
    pub files: Cell<u64>,
    /// Files loaded for the first time.
    pub first_loads: Cell<u64>,
    /// Files loaded again after the collector dropped them.
    pub repeat_loads: Cell<u64>,
    /// Files keep holds.
    pub held: Cell<u64>,
    /// Files keep could not hold because the set was full.
    pub held_full: Cell<u64>,
}

/// The step watch's base for the hang text (the watch thread writes it; plain reads of the counters).
#[repr(C)]
pub struct Hang {
    /// The key a synchronous load waits for (0: none; interlocked).
    pub waiting: AtomicI64,
    /// The asset manager's count per type at the last look.
    pub types: Cell<[u32; TYPES]>,
    /// The synchronous loads at the last look.
    pub loads: Cell<u64>,
    /// Their microseconds at the last look.
    pub us: Cell<u64>,
}

/// Shape order's one state.
pub static STATE: State = State {
    installed: Flag::new(false),
    restored: Flag::new(false),
    mode: Cell::new(OFF),
    done: Cell::new(0),
    stubs: Cell::new(Address::NULL),
    calls: Cell::new([
        call_of(CALL_REMOVE),
        call_of(CALL_ADD),
        call_of(CALL_PREPASS),
        call_of(CALL_SHAPE_REQUEST),
        call_of(CALL_MESH_REQUEST),
        call_of(CALL_NOTIFY),
    ]),
    current: Cell::new(Removal { compound: Address::NULL, index: 0, pending: 0 }),
    ring: Cell::new([MoveRow { tick: 0, from: 0, to: 0, count: 0 }; RING]),
    rows: AtomicI64::new(0),
    failures: AtomicI64::new(0),
    stage: Cell::new(CText::of(c"idle")),
    counts: Counts {
        removals: Cell::new(0),
        moves: Cell::new(0),
        appends: Cell::new(0),
        native: Cell::new(0),
        tick: Cell::new(u64::MAX),
        frame_moves: Cell::new(0),
        waits: Cell::new(0),
        wait_passes: Cell::new(0),
        wait_us: Cell::new(0),
        wait_max_us: Cell::new(0),
        last_pending: Cell::new(0),
        given_up: Cell::new(0),
        given_up_file: Cell::new(0),
        late: Cell::new(0),
        late_file: Cell::new(0),
        behind_file: Cell::new(0),
        requests: Cell::new(0),
        cached_hits: Cell::new(0),
        loads: Cell::new(0),
        load_us: Cell::new(0),
        load_max_us: Cell::new(0),
        passed: Cell::new(0),
        alt_keys: Cell::new(0),
        mass_forced: Cell::new(0),
        resident: Cell::new(0),
        direct: Cell::new(0),
        invalid: Cell::new(0),
        unloaded: Cell::new(0),
        boot_moves: Cell::new(0),
        boot_forced: Cell::new(0),
        boot_loads: Cell::new(0),
        boot_native: Cell::new(0),
    },
    scenes: Scenes {
        seen: Cell::new([Opaque::NULL; SCENES]),
        count: Cell::new(0),
        syncs: Cell::new(0),
        sync_tick: Cell::new(0),
        sync_tick_set: Flag::new(false),
    },
    files: Files {
        keep_on: Flag::new(false),
        seen: Cell::new([0; SEEN]),
        seen_flags: Cell::new([0; SEEN]),
        files: Cell::new(0),
        first_loads: Cell::new(0),
        repeat_loads: Cell::new(0),
        held: Cell::new(0),
        held_full: Cell::new(0),
    },
    hang: Hang {
        waiting: AtomicI64::new(0),
        types: Cell::new([0; TYPES]),
        loads: Cell::new(0),
        us: Cell::new(0),
    },
    pin_copy: Cell::new([0; PIN_COPY]),
};
