//! What the octree probe keeps: the join's sort buffers (`STATE`), the shared tables (`TABLES`, zero at start)
//! and the install, build, record, agreement, snapshot and hot-join fields (`SHARED`). C reads and writes every
//! table and field under its C name through the generated shell (c_api.rs `state`); the tables and most fields
//! are used under the octree lock, the rows' and failures' counters and the builder view interlocked.
use crate::win_ffi::c_long;
use core::ffi::{c_int, c_uint, c_void};

use x4::data::object_nav_octree_builder as builder;
use x4::sync::Lock;
use x4::{Address, AtomicI32, AtomicI64, CText, Cell};

use super::types::{
    Candidate, DEFAULT_DELAY, DUE_MAX, Fresh, GATE_CLIENTS_MAX, Hidden, Invalidation, Lookup, NEVER,
    NOCT_FRESH, NOCT_HIDDEN, NOCT_INVALS, NOCT_JOIN_MARKS, NOCT_JOIN_WAITS, NOCT_LEAVE_COUNTS,
    NOCT_LOOK_FRAME, NOCT_LOOK_RING, NOCT_ORDER, NOCT_RECORDS, NOCT_RING, NOCT_SNAPS, Order, PIN_BYTES,
    Record, Report, Shown, Snapshot,
};

/// The size of X4's octree builder (the snapshot's scratch builder).
pub const NOCT_BUILDER_SIZE: usize = builder::proposed::SIZE as usize;

/// X4's part collector (the builder's vtable slot 1).
pub type CollectFn = extern "C" fn(*mut c_void);
/// X4's lookup of an object by ID.
pub type LookupFn = extern "C" fn(*mut *mut c_void, u64) -> *mut *mut c_void;
/// X4's growth of a vector of transformed pointers.
pub type AppendFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void);
/// The tests' stand-in for X4's octree request.
pub type RequestFn = extern "C" fn(*mut c_void, u64, u32);
/// The tests' stand-in for X4's octree lookup in the cache.
pub type GetFn = extern "C" fn(*mut c_void, *mut *mut c_void, *mut c_void, u32, u32) -> *mut *mut c_void;

/// Scratch used by the main thread under the octree lock.
#[repr(C, align(16))]
pub struct State {
    /// Static copy used for whole-function checks on the original bytes.
    pub pin: Cell<[u8; PIN_BYTES]>,
    /// Main-thread candidates in table order for a deadline join.
    pub due: Cell<[Candidate; DUE_MAX]>,
    /// Main-thread candidates in assignment order for replay.
    pub replay: Cell<[Candidate; DUE_MAX]>,
    /// Keys removed from the shared queue before the join calls the collector.
    pub snapshot_keys: Cell<[u64; NOCT_FRESH]>,
    /// Unique portable requests collected at the join.
    pub fresh: Cell<[Fresh; NOCT_FRESH]>,
}

/// One static list across joins.
pub static STATE: State = State {
    pin: Cell::new([0; PIN_BYTES]),
    due: Cell::new([Candidate { key: 0, generation: 0 }; DUE_MAX]),
    replay: Cell::new([Candidate { key: 0, generation: 0 }; DUE_MAX]),
    snapshot_keys: Cell::new([0; NOCT_FRESH]),
    fresh: Cell::new([Fresh { key: 0, portable: 0, generation: 0, class: 0 }; NOCT_FRESH]),
};

/// The snapshot's scratch builder, aligned as X4 keeps a builder.
#[repr(C, align(16))]
pub struct Builder(pub Cell<[u8; NOCT_BUILDER_SIZE]>);

/// The shared tables, all zero at start (kept apart from `SHARED` so they take no room in the image).
#[repr(C)]
pub struct Tables {
    /// Seen by C as `noct_ring`: the shown rows' ring, written under the lock at an interlocked index.
    pub ring: Cell<[Shown; NOCT_RING]>,
    /// Seen by C as `noct_records`: one record per request, key = ID*2+flag.
    pub records: Cell<[Record; NOCT_RECORDS]>,
    /// Seen by C as `noct_hidden`: octrees a lookup reads as absent until their due tick.
    pub hidden: Cell<[Hidden; NOCT_HIDDEN]>,
    /// Seen by C as `noct_invals`: invalidations; builds popped before their serial are stale.
    pub invals: Cell<[Invalidation; NOCT_INVALS]>,
    /// Seen by C as `noct_order`: 'agreed''s index -> record (key, generation), agreement and publication.
    pub order: Cell<[Order; NOCT_ORDER]>,
    /// Seen by C as `noct_fresh`: the records opened since the last join.
    pub fresh: Cell<[u64; NOCT_FRESH]>,
    /// Seen by C as `noct_slot_reports`: the latest report of each slot.
    pub slot_reports: Cell<[Report; GATE_CLIENTS_MAX]>,
    /// Seen by C as `noct_look_frame`: the frame's lookup rows (under the lock).
    pub look_frame: Cell<[Lookup; NOCT_LOOK_FRAME]>,
    /// Seen by C as `noct_look_ring`: the lookup rows' ring (interlocked index).
    pub look_ring: Cell<[Lookup; NOCT_LOOK_RING]>,
    /// Seen by C as `noct_snaps`: snapshots by key.
    pub snaps: Cell<[Snapshot; NOCT_SNAPS]>,
    /// Seen by C as `noct_snap_fresh`: the snapshots to capture at the next join.
    pub snap_fresh: Cell<[u64; NOCT_FRESH]>,
    /// Seen by C as `noct_scratch_builder`: the join's scratch builder (main thread).
    pub scratch_builder: Builder,
    /// Seen by C as `noct_join_waits`: the octrees a joiner's first join waits for.
    pub join_waits: Cell<[u64; NOCT_JOIN_WAITS]>,
    /// Seen by C as `noct_join_marks`: keys the session held hidden that had no octree here at the admission.
    pub join_marks: Cell<[u64; NOCT_JOIN_MARKS]>,
    /// Seen by C as `noct_join_extra`: what the joiner's own load asked for and the session has no record of.
    pub join_extra: Cell<[u64; NOCT_JOIN_WAITS]>,
    /// Seen by C as `noct_join_swept`: what the joiner's first join took out behind its wait.
    pub join_swept: Cell<[u64; NOCT_LEAVE_COUNTS]>,
}

/// The empty shown row.
const NO_SHOWN: Shown = Shown {
    tick: 0,
    id: 0,
    micros: 0,
    due: 0,
    index: 0,
    content: 0,
    cells: 0,
    flag: 0,
    joined: 0,
    snapshot: 0,
    pad: [0; 5],
};
/// The free record.
const NO_RECORD: Record = Record {
    key: 0,
    due: 0,
    generation: 0,
    micros: 0,
    index: 0,
    opened: 0,
    content: 0,
    cells: 0,
    octree: Address::NULL,
    state: 0,
    inlined: 0,
    snapshot: 0,
    pad: [0; 5],
};
/// The empty lookup row.
const NO_LOOKUP: Lookup = Lookup { tick: 0, id: 0, count: 0, site: 0, flag: 0, ask: 0, result: 0 };
/// The free snapshot.
const NO_SNAPSHOT: Snapshot =
    Snapshot { key: 0, tick: 0, parts: Address::NULL, count: 0, state: 0, bounds: [0; 0x30], pad: [0; 3] };

/// The shared tables.
pub static TABLES: Tables = Tables {
    ring: Cell::new([NO_SHOWN; NOCT_RING]),
    records: Cell::new([NO_RECORD; NOCT_RECORDS]),
    hidden: Cell::new([Hidden { octree: Address::NULL, due: 0, key: 0 }; NOCT_HIDDEN]),
    invals: Cell::new([Invalidation { id: 0, serial: 0 }; NOCT_INVALS]),
    order: Cell::new(
        [Order { key: 0, generation: 0, assigned: 0, agreed: 0, shown: 0, pad: [0; 6] }; NOCT_ORDER],
    ),
    fresh: Cell::new([0; NOCT_FRESH]),
    slot_reports: Cell::new([Report { first: 0, bits: [0; 16], seen: 0, pad: [0; 4] }; GATE_CLIENTS_MAX]),
    look_frame: Cell::new([NO_LOOKUP; NOCT_LOOK_FRAME]),
    look_ring: Cell::new([NO_LOOKUP; NOCT_LOOK_RING]),
    snaps: Cell::new([NO_SNAPSHOT; NOCT_SNAPS]),
    snap_fresh: Cell::new([0; NOCT_FRESH]),
    scratch_builder: Builder(Cell::new([0; NOCT_BUILDER_SIZE])),
    join_waits: Cell::new([0; NOCT_JOIN_WAITS]),
    join_marks: Cell::new([0; NOCT_JOIN_MARKS]),
    join_extra: Cell::new([0; NOCT_JOIN_WAITS]),
    join_swept: Cell::new([0; NOCT_LEAVE_COUNTS]),
};

/// The install: set on the UI thread at arm and restore (the snapshot's scratch and event at arm); the stage by
/// any thread's failure.
pub struct Install {
    /// Seen by C as `noct_installed`.
    pub installed: Cell<c_int>,
    /// Seen by C as `noct_restored`.
    pub restored: Cell<c_int>,
    /// Seen by C as `noct_mode`.
    pub mode: Cell<c_int>,
    /// Seen by C as `noct_done`.
    pub done: Cell<c_uint>,
    /// Seen by C as `noct_delay`.
    pub delay: Cell<c_uint>,
    /// Seen by C as `noct_stubs`.
    pub stubs: Cell<Address>,
    /// Seen by C as `noct_lock`.
    pub lock: Lock,
    /// Seen by C as `noct_lock_ready`.
    pub lock_ready: Cell<c_int>,
    /// Seen by C as `noct_open`: manual reset; signaled = builds may run.
    pub open: Cell<*mut c_void>,
    /// Seen by C as `noct_snapshot`.
    pub snapshot: Cell<c_int>,
    /// Seen by C as `noct_slot1_swapped`.
    pub slot1_swapped: Cell<c_int>,
    /// Seen by C as `noct_view_ask_done`.
    pub view_ask_done: Cell<c_int>,
    /// Seen by C as `noct_slot1_original`.
    pub slot1_original: Cell<Option<CollectFn>>,
    /// Seen by C as `noct_lookup_original`.
    pub lookup_original: Cell<Option<LookupFn>>,
    /// Seen by C as `noct_append_original`.
    pub append_original: Cell<Option<AppendFn>>,
    /// Seen by C as `noct_snap_event`: manual reset; set when a join has taken its snapshots.
    pub snap_event: Cell<*mut c_void>,
    /// Seen by C as `noct_snap_scratch`: NOCT_SNAP_PARTS parts.
    pub snap_scratch: Cell<Address>,
    /// Seen by C as `noct_stage`.
    pub stage: Cell<CText>,
}

/// The builds, under the lock: what the builder thread holds and whether the builds are closed ('sync');
/// drained and drain_join: the join (main thread). Counters: pops..waited under the lock; joins..held_deferred:
/// the join.
pub struct Builds {
    /// Seen by C as `noct_closed`.
    pub closed: Cell<c_int>,
    /// Seen by C as `noct_busy`.
    pub busy: Cell<c_int>,
    /// Seen by C as `noct_held`.
    pub held: Cell<c_int>,
    /// Seen by C as `noct_deferred`.
    pub deferred: Cell<c_int>,
    /// Seen by C as `noct_joining`.
    pub joining: Cell<c_int>,
    /// Seen by C as `noct_drained`.
    pub drained: Cell<c_int>,
    /// Seen by C as `noct_drain_join`.
    pub drain_join: Cell<c_int>,
    /// Seen by C as `noct_pops`.
    pub pops: Cell<u64>,
    /// Seen by C as `noct_builds`.
    pub builds: Cell<u64>,
    /// Seen by C as `noct_deferrals`.
    pub deferrals: Cell<u64>,
    /// Seen by C as `noct_join_builds`.
    pub join_builds: Cell<u64>,
    /// Seen by C as `noct_free_builds`.
    pub free_builds: Cell<u64>,
    /// Seen by C as `noct_build_us`.
    pub build_us: Cell<u64>,
    /// Seen by C as `noct_max_build_us`.
    pub max_build_us: Cell<u64>,
    /// Seen by C as `noct_waited`.
    pub waited: Cell<u64>,
    /// Seen by C as `noct_joins`.
    pub joins: Cell<u64>,
    /// Seen by C as `noct_join_passes`.
    pub join_passes: Cell<u64>,
    /// Seen by C as `noct_join_us`.
    pub join_us: Cell<u64>,
    /// Seen by C as `noct_max_join_us`.
    pub max_join_us: Cell<u64>,
    /// Seen by C as `noct_last_pending`.
    pub last_pending: Cell<u64>,
    /// Seen by C as `noct_max_pending`.
    pub max_pending: Cell<u64>,
    /// Seen by C as `noct_held_deferred`.
    pub held_deferred: Cell<u64>,
    /// Seen by C as `noct_asks_held`.
    pub asks_held: Cell<u64>,
}

/// The rows' counters (interlocked) and the frame's lookup rows (under the lock).
pub struct Rows {
    /// Seen by C as `noct_rows`.
    pub rows: AtomicI64,
    /// Seen by C as `noct_failures`.
    pub failures: AtomicI64,
    /// Seen by C as `noct_looks`.
    pub looks: AtomicI64,
    /// Seen by C as `noct_look_frame_count`.
    pub look_frame_count: Cell<c_uint>,
    /// Seen by C as `noct_look_overflow`.
    pub look_overflow: Cell<u64>,
}

/// The records' counts, generations, serials and counters, under the lock (drain_us: the first join's drain).
pub struct Records {
    /// Seen by C as `noct_hidden_count`.
    pub hidden_count: Cell<c_uint>,
    /// Seen by C as `noct_record_count`.
    pub record_count: Cell<c_uint>,
    /// Seen by C as `noct_live`: records requested, built or no-op, not yet shown.
    pub live: Cell<c_uint>,
    /// Seen by C as `noct_gen`.
    pub generation: Cell<u64>,
    /// Seen by C as `noct_serial`.
    pub serial: Cell<u64>,
    /// Seen by C as `noct_inval_count`.
    pub inval_count: Cell<u64>,
    /// Seen by C as `noct_visible_tick`: the last join's tick.
    pub visible_tick: Cell<u64>,
    /// Seen by C as `noct_next_due`: the next due tick ('deadline').
    pub next_due: Cell<u64>,
    /// Seen by C as `noct_requested`.
    pub requested: Cell<u64>,
    /// Seen by C as `noct_published`.
    pub published: Cell<u64>,
    /// Seen by C as `noct_hides`.
    pub hides: Cell<u64>,
    /// Seen by C as `noct_rerequests`.
    pub rerequests: Cell<u64>,
    /// Seen by C as `noct_view_asks`: asks of this PC's own display, which reads only.
    pub view_asks: Cell<u64>,
    /// Seen by C as `noct_invalidations`.
    pub invalidations: Cell<u64>,
    /// Seen by C as `noct_stale`.
    pub stale: Cell<u64>,
    /// Seen by C as `noct_unrecorded`.
    pub unrecorded: Cell<u64>,
    /// Seen by C as `noct_inline`.
    pub inline: Cell<u64>,
    /// Seen by C as `noct_inline_us`.
    pub inline_us: Cell<u64>,
    /// Seen by C as `noct_max_inline_us`.
    pub max_inline_us: Cell<u64>,
    /// Seen by C as `noct_postponed`.
    pub postponed: Cell<u64>,
    /// Seen by C as `noct_max_records`.
    pub max_records: Cell<u64>,
    /// Seen by C as `noct_max_hidden`.
    pub max_hidden: Cell<u64>,
    /// Seen by C as `noct_drain_us`.
    pub drain_us: Cell<u64>,
}

/// 'agreed', under the lock: the indices, this client's report, the receipt's totals and keys hash; held_id and
/// held_flag: the builder thread's popped ID.
pub struct Agreed {
    /// Seen by C as `noct_fresh_count`.
    pub fresh_count: Cell<c_uint>,
    /// Seen by C as `noct_next_index`.
    pub next_index: Cell<u64>,
    /// Seen by C as `noct_shown_index`.
    pub shown_index: Cell<u64>,
    /// Seen by C as `noct_local_w`.
    pub local_w: Cell<u64>,
    /// Seen by C as `noct_agreed_total`.
    pub agreed_total: Cell<u64>,
    /// Seen by C as `noct_keys_hash`.
    pub keys_hash: Cell<u64>,
    /// Seen by C as `noct_local_records`.
    pub local_records: Cell<u64>,
    /// Seen by C as `noct_reports`.
    pub reports: Cell<u64>,
    /// Seen by C as `noct_max_wait`.
    pub max_wait: Cell<u64>,
    /// Seen by C as `noct_held_id`.
    pub held_id: Cell<u64>,
    /// Seen by C as `noct_unheard`.
    pub unheard: Cell<u64>,
    /// Seen by C as `noct_silent`: the last admission's slots without a report of their own (bit k-1: slot k).
    pub silent: Cell<c_uint>,
    /// Seen by C as `noct_held_flag`.
    pub held_flag: Cell<u32>,
    /// Seen by C as `noct_enumerated`.
    pub enumerated: Cell<c_int>,
}

/// The snapshots, under the lock; main_view: the join (main thread); builder_view: the builder thread's bank
/// view, interlocked.
pub struct Snapshots {
    /// Seen by C as `noct_snap_count`.
    pub count: Cell<c_uint>,
    /// Seen by C as `noct_snap_fresh_count`.
    pub fresh_count: Cell<c_uint>,
    /// Seen by C as `noct_builder_view`.
    pub builder_view: AtomicI32,
    /// Seen by C as `noct_main_view`.
    pub main_view: Cell<c_long>,
    /// Seen by C as `noct_snap_captured`.
    pub captured: Cell<u64>,
    /// Seen by C as `noct_snap_gone`.
    pub gone: Cell<u64>,
    /// Seen by C as `noct_snap_used`.
    pub used: Cell<u64>,
    /// Seen by C as `noct_snap_live`.
    pub live: Cell<u64>,
    /// Seen by C as `noct_snap_waits`.
    pub waits: Cell<u64>,
    /// Seen by C as `noct_snap_max_parts`.
    pub max_parts: Cell<u64>,
    /// Seen by C as `noct_snap_us`.
    pub us: Cell<u64>,
    /// Seen by C as `noct_snap_max_us`.
    pub max_us: Cell<u64>,
    /// Seen by C as `noct_snap_dropped`.
    pub dropped: Cell<u64>,
}

/// Hot join, main thread (under the lock at the adoption): the first join's wait, the counts of
/// join_native=records:waited_ms:left:added, the marks; the journal replay's bound and inline builds.
pub struct HotJoin {
    /// Seen by C as `noct_join_nwaits`.
    pub wait_count: Cell<c_uint>,
    /// Seen by C as `noct_join_native_records`.
    pub native_records: Cell<u64>,
    /// Seen by C as `noct_join_waited_ms`.
    pub waited_ms: Cell<u64>,
    /// Seen by C as `noct_join_wait_left`.
    pub wait_left: Cell<u64>,
    /// Seen by C as `noct_join_shown_added`.
    pub shown_added: Cell<u64>,
    /// Seen by C as `noct_join_hold`.
    pub hold: Cell<c_int>,
    /// Seen by C as `noct_join_hold_ms`.
    pub hold_ms: Cell<c_uint>,
    /// Seen by C as `noct_join_nmarked`.
    pub mark_count: Cell<c_uint>,
    /// Seen by C as `noct_join_marked_hides`.
    pub marked_hides: Cell<u64>,
    /// Seen by C as `noct_join_nextra`.
    pub extra_count: Cell<c_uint>,
    /// Seen by C as `noct_join_sweep`: the first join takes them out again, once.
    pub sweep: Cell<c_int>,
    /// Seen by C as `noct_join_replay_until`: set by session/join at the admission (no bound) and the handover.
    pub replay_until: Cell<u64>,
    /// Seen by C as `noct_replay_inline`.
    pub replay_inline: Cell<u64>,
    /// Seen by C as `noct_replay_unbuilt`.
    pub replay_unbuilt: Cell<u64>,
    /// Seen by C as `noct_replay_inline_us`.
    pub replay_inline_us: Cell<u64>,
}

/// What the unit tests point the probe at.
pub struct Tests {
    /// Seen by C as `noct_view_override`: the bank view a lookup reads in place of X4's.
    pub view_override: Cell<Address>,
    /// Seen by C as `noct_join_request_test`.
    pub request: Cell<Option<RequestFn>>,
    /// Seen by C as `noct_join_get_test`.
    pub get: Cell<Option<GetFn>>,
}

/// The module's fields outside the tables.
pub struct Shared {
    /// The install.
    pub install: Install,
    /// The builds.
    pub builds: Builds,
    /// The rows' counters.
    pub rows: Rows,
    /// The records' counters.
    pub records: Records,
    /// 'agreed'.
    pub agreed: Agreed,
    /// The snapshots.
    pub snapshots: Snapshots,
    /// The hot join.
    pub join: HotJoin,
    /// The tests' stand-ins.
    pub tests: Tests,
}

/// The module's fields, C's initial values.
pub static SHARED: Shared = Shared {
    install: Install {
        installed: Cell::new(0),
        restored: Cell::new(0),
        mode: Cell::new(0),
        done: Cell::new(0),
        delay: Cell::new(DEFAULT_DELAY),
        stubs: Cell::new(Address::NULL),
        lock: Lock::new(),
        lock_ready: Cell::new(0),
        open: Cell::new(core::ptr::null_mut()),
        snapshot: Cell::new(0),
        slot1_swapped: Cell::new(0),
        view_ask_done: Cell::new(0),
        slot1_original: Cell::new(None),
        lookup_original: Cell::new(None),
        append_original: Cell::new(None),
        snap_event: Cell::new(core::ptr::null_mut()),
        snap_scratch: Cell::new(Address::NULL),
        stage: Cell::new(CText::of(c"idle")),
    },
    builds: Builds {
        closed: Cell::new(0),
        busy: Cell::new(0),
        held: Cell::new(0),
        deferred: Cell::new(0),
        joining: Cell::new(0),
        drained: Cell::new(0),
        drain_join: Cell::new(0),
        pops: Cell::new(0),
        builds: Cell::new(0),
        deferrals: Cell::new(0),
        join_builds: Cell::new(0),
        free_builds: Cell::new(0),
        build_us: Cell::new(0),
        max_build_us: Cell::new(0),
        waited: Cell::new(0),
        joins: Cell::new(0),
        join_passes: Cell::new(0),
        join_us: Cell::new(0),
        max_join_us: Cell::new(0),
        last_pending: Cell::new(0),
        max_pending: Cell::new(0),
        held_deferred: Cell::new(0),
        asks_held: Cell::new(0),
    },
    rows: Rows {
        rows: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        looks: AtomicI64::new(0),
        look_frame_count: Cell::new(0),
        look_overflow: Cell::new(0),
    },
    records: Records {
        hidden_count: Cell::new(0),
        record_count: Cell::new(0),
        live: Cell::new(0),
        generation: Cell::new(0),
        serial: Cell::new(0),
        inval_count: Cell::new(0),
        visible_tick: Cell::new(0),
        next_due: Cell::new(NEVER),
        requested: Cell::new(0),
        published: Cell::new(0),
        hides: Cell::new(0),
        rerequests: Cell::new(0),
        view_asks: Cell::new(0),
        invalidations: Cell::new(0),
        stale: Cell::new(0),
        unrecorded: Cell::new(0),
        inline: Cell::new(0),
        inline_us: Cell::new(0),
        max_inline_us: Cell::new(0),
        postponed: Cell::new(0),
        max_records: Cell::new(0),
        max_hidden: Cell::new(0),
        drain_us: Cell::new(0),
    },
    agreed: Agreed {
        fresh_count: Cell::new(0),
        next_index: Cell::new(0),
        shown_index: Cell::new(0),
        local_w: Cell::new(0),
        agreed_total: Cell::new(0),
        // The FNV-1a offset basis: the keys hash of no assignment.
        keys_hash: Cell::new(0xcbf2_9ce4_8422_2325),
        local_records: Cell::new(0),
        reports: Cell::new(0),
        max_wait: Cell::new(0),
        held_id: Cell::new(0),
        unheard: Cell::new(0),
        silent: Cell::new(0),
        held_flag: Cell::new(0),
        enumerated: Cell::new(0),
    },
    snapshots: Snapshots {
        count: Cell::new(0),
        fresh_count: Cell::new(0),
        builder_view: AtomicI32::new(-1),
        main_view: Cell::new(-1),
        captured: Cell::new(0),
        gone: Cell::new(0),
        used: Cell::new(0),
        live: Cell::new(0),
        waits: Cell::new(0),
        max_parts: Cell::new(0),
        us: Cell::new(0),
        max_us: Cell::new(0),
        dropped: Cell::new(0),
    },
    join: HotJoin {
        wait_count: Cell::new(0),
        native_records: Cell::new(0),
        waited_ms: Cell::new(0),
        wait_left: Cell::new(0),
        shown_added: Cell::new(0),
        hold: Cell::new(0),
        hold_ms: Cell::new(300_000),
        mark_count: Cell::new(0),
        marked_hides: Cell::new(0),
        extra_count: Cell::new(0),
        sweep: Cell::new(0),
        replay_until: Cell::new(0),
        replay_inline: Cell::new(0),
        replay_unbuilt: Cell::new(0),
        replay_inline_us: Cell::new(0),
    },
    tests: Tests { view_override: Cell::new(Address::NULL), request: Cell::new(None), get: Cell::new(None) },
};
