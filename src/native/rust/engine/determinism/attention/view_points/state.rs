//! Everything the module keeps: one `State`, its parts by concern (the C module's statics and types.h structs, in
//! C's field order and types, because C tests and neighbours read them by their C names through c_api.rs).
//!
//! Owners: the frame thread arms and latches; every evaluation and the latch run under `lock` (recursive: X4 calls
//! back into the hook from inside an evaluation); fields marked "any thread" are atomics; the status row reads the
//! counters without the lock, as C does. Never a `&mut` into the state.
use x4::c::{Opaque, c_int};
use x4::patch::{OwnPage, Site, Stub};
use x4::sync::Lock;
use x4::{AtomicI32, AtomicI64, CText, Cell, Component, Flag, PinBuffer};

use super::c_api::UiStackOverride;
use super::types::*;

/// How arming went (C's struct view_points_arming). Arm and restore write it on the frame thread.
#[repr(C)]
pub struct Arming {
    /// Our sites are in.
    pub patched: Flag,
    /// The stop put X4's bytes back.
    pub restored: Flag,
    /// The last step of arming, or why it failed.
    pub stage: Cell<CText>,
    /// Evaluations off the frame thread (any thread).
    pub foreign: AtomicI64,
}
x4::cell_struct!(Arming { patched, restored, stage, foreign });

/// The set before the last latch, and where the latched set came from (C's struct view_points_latched).
#[repr(C)]
pub struct Before {
    /// The view points before the last latch that changed the set.
    pub points: Cell<[Option<Component>; POINTS_MAX]>,
    /// Each latched view point's zone at the last latch.
    pub zones: Cell<[Option<Component>; POINTS_MAX]>,
    /// Their runtime IDs.
    pub zone_ids: Cell<[u64; POINTS_MAX]>,
    /// Entries of `points`.
    pub count: Cell<u32>,
    /// Where the latched set came from.
    pub source: Cell<LatchSource>,
    /// Dead slots' spacesuits in the latched set.
    pub suits: Cell<u32>,
    /// Players whose view point followed them into a different zone.
    pub followed: Cell<u32>,
    /// Latches with at least one such player.
    pub follow_latches: Cell<u64>,
    /// Runtime IDs of `points`.
    pub ids: Cell<[u64; POINTS_MAX]>,
}
x4::cell_struct!(Before { points, zones, zone_ids, count, source, suits, followed, follow_latches, ids });

/// Phantom players' ships at the last latch (C's struct view_points_phantom_set). Written by the latch.
#[repr(C)]
pub struct PhantomShips {
    /// The ships.
    pub ships: Cell<[Option<Component>; PHANTOMS_MAX]>,
    /// Their runtime IDs.
    pub ids: Cell<[u64; PHANTOMS_MAX]>,
    /// Ships latched.
    pub count: Cell<u32>,
}
x4::cell_struct!(PhantomShips { ships, ids, count });

/// The status row's counters: this step's (`frame_*`) and the session's (C's struct view_points_counts).
#[repr(C)]
pub struct Counts {
    /// Evaluations X4 asked for this step.
    pub frame_calls: Cell<u64>,
    /// compute_attention runs this step.
    pub frame_evaluations: Cell<u64>,
    /// 'observe': results that differed from X4's own this step.
    pub frame_differ: Cell<u64>,
    /// Results per level this step.
    pub frame_levels: Cell<[u64; LEVELS]>,
    /// Evaluations X4 asked for.
    pub calls: Cell<u64>,
    /// compute_attention runs.
    pub evaluations: Cell<u64>,
    /// 'observe': results that differed.
    pub differ: Cell<u64>,
    /// The step of the first difference.
    pub first_differ: Cell<u64>,
    /// Levels the gate itself recomputed.
    pub refreshes: Cell<u64>,
    /// Latches made.
    pub latches: Cell<u64>,
    /// X4 objects that could not be read.
    pub unreadable: Cell<u64>,
    /// The gate's own SetAttention calls in progress.
    pub refreshing: Cell<u32>,
}
x4::cell_struct!(Counts {
    frame_calls,
    frame_evaluations,
    frame_differ,
    frame_levels,
    calls,
    evaluations,
    differ,
    first_differ,
    refreshes,
    latches,
    unreadable,
    refreshing
});

/// The stub page and the re-parent rule (C's struct view_points_sites).
#[repr(C)]
pub struct Sites {
    /// The ConnectTo stub's page.
    pub stub: Cell<Option<Stub<STUB_SIZE>>>,
    /// Tests: 0 keeps X4's re-parent rule for its own player only.
    pub connect_on: Flag,
    /// ConnectTo's calls through the stub (any thread).
    pub connect_calls: AtomicI64,
    /// The raises they made (any thread).
    pub connect_raises: AtomicI64,
    /// The pin check's copy: fits the largest needed function.
    pub pin_copy: PinBuffer<PIN_COPY_SIZE>,
}
x4::cell_struct!(Sites { stub, connect_on, connect_calls, connect_raises, pin_copy });

/// Diagnostic rows and the callers table (C's struct view_points_rows). Written by evaluations.
#[repr(C)]
pub struct Rows {
    /// The last rows, a ring.
    pub ring: Cell<[ChangeRow; ROWS_KEPT]>,
    /// Objects with their last levels (open addressing).
    pub seen: Cell<[SeenObject; OBJECTS_REMEMBERED]>,
    /// Rows written (any thread).
    pub count: AtomicI64,
    /// Rows have started (with the first admitted step).
    pub started: Flag,
    /// Objects not remembered: the table was full.
    pub full: Cell<u64>,
    /// Trigger and caller pairs, kept sorted.
    pub callers: Cell<[CallerPair; CALLER_PAIRS]>,
    /// Pairs in use.
    pub caller_count: Cell<u32>,
    /// Evaluations of pairs past the table.
    pub caller_other: Cell<u64>,
}
x4::cell_struct!(Rows { ring, seen, count, started, full, callers, caller_count, caller_other });

/// Evaluations kept out, counted (C's struct view_points_filter_counts).
#[repr(C)]
pub struct FilterCounts {
    /// Per trigger call site.
    pub trigger_counts: Cell<[u64; TRIGGERS]>,
    /// Per client-local scope.
    pub ui_counts: Cell<[u64; UI_SCOPES]>,
    /// Answered with the current level by the UI filter.
    pub ui_blocked: Cell<u64>,
    /// Left to X4: the object is this client's own.
    pub ui_local: Cell<u64>,
}
x4::cell_struct!(FilterCounts { trigger_counts, ui_counts, ui_blocked, ui_local });

/// Refreshes owed by the latch (C's struct view_points_refresh).
#[repr(C)]
pub struct Refresh {
    /// 1: a refresh is owed; 2: with the first latch's own part.
    pub owed: Cell<u32>,
    /// Zones refreshed that a view point left for another sector.
    pub sector_moves: Cell<u64>,
}
x4::cell_struct!(Refresh { owed, sector_moves });

/// Phantom players: routes and counts (C's struct view_points_phantoms). Armed before the first step.
#[repr(C)]
pub struct Phantoms {
    /// Each phantom player's route.
    pub routes: Cell<[Route; PHANTOMS_MAX]>,
    /// Phantom players.
    pub players: Cell<u32>,
    /// Ticks per stop.
    pub hop_ticks: Cell<u32>,
    /// Ticks player k runs ahead, per k.
    pub stagger_ticks: Cell<u32>,
    /// Each one's zone at the last latch.
    pub zones: Cell<[Option<Component>; PHANTOMS_MAX]>,
    /// Latches with another set or zone.
    pub moves: Cell<u64>,
    /// Phantom players with no stop left.
    pub gone: Cell<u64>,
    /// The saved-ID lookup (tests replace it).
    pub lookup: Cell<Option<extern "C" fn(u64, &mut u64) -> Option<Component>>>,
}
x4::cell_struct!(Phantoms { routes, players, hop_ticks, stagger_ticks, zones, moves, gone, lookup });

/// Where view points come from (C's struct view_points_source). Armed before the first step; counted by the latch.
#[repr(C)]
pub struct Source {
    /// native_gate_view_points_source.
    pub mode: Cell<SourceMode>,
    /// The source was armed.
    pub armed: Flag,
    /// Latches of the player object with no ship to take.
    pub ship_misses: Cell<u64>,
    /// native_gate_view_points_mask: the slots that count.
    pub slot_mask: Cell<u32>,
    /// Slots left out by the mask.
    pub masked: Cell<u64>,
    /// native_gate_view_present: slots left out, summed over latches.
    pub nobody: Cell<u64>,
    /// The slots left out at the last latch.
    pub nobody_mask: Cell<u32>,
}
x4::cell_struct!(Source { mode, armed, ship_misses, slot_mask, masked, nobody, nobody_mask });

/// The module's whole state.
#[repr(C, align(16))]
pub struct State {
    /// What the module does (armed once).
    pub mode: Cell<Mode>,
    /// Armed and installed.
    pub installed: Flag,
    /// Evaluations use the view points (any thread).
    pub active: AtomicI32,
    /// Failed checks: the next gate check stops the gate (any thread).
    pub failures: AtomicI64,
    /// Tests only: replaces X4's SetAttention.
    pub set_attention_override: Cell<Option<extern "C" fn(Option<Component>, c_int)>>,
    /// How arming went.
    pub arming: Arming,
    /// Serialises evaluations and the latch: they share the shadow record (recursive).
    pub lock: Lock,
    /// The lock is initialised.
    pub lock_ready: Flag,
    /// The latched view points.
    pub points: Cell<[Option<Component>; POINTS_MAX]>,
    /// Entries of `points`.
    pub count: Cell<u32>,
    /// A latch has been made (C's unsigned flag).
    pub latched: Cell<u32>,
    /// The latched points' runtime IDs.
    pub ids: Cell<[u64; POINTS_MAX]>,
    /// The set before the last latch.
    pub before: Before,
    /// Phantom players' ships at the last latch.
    pub phantom_ships: PhantomShips,
    /// The step the frame counters are of (u64::MAX: none yet).
    pub tick: Cell<u64>,
    /// Evaluations in progress (X4 re-enters the hook from inside one).
    pub depth: Cell<u32>,
    /// The status row's counters.
    pub counts: Counts,
    /// Our page near X4's image (None before arming).
    pub page: Cell<Option<OwnPage<PAGE_SIZE>>>,
    /// The stub page and the re-parent rule.
    pub sites: Sites,
    /// The universe loads in X4's attention functions, redirected to our page's universe word.
    pub loads: [Site; LOAD_SITES],
    /// SetAttention's compute_attention call (slot 703), through our page's hook word.
    pub hook_call: Site,
    /// SetAttention's call of slot 688, through our page's second hook word (kept_end.rs).
    pub active_call: Site,
    /// ConnectTo's SetAttention call, through the stub.
    pub connect_call: Site,
    /// Each latched point's pilot slot.
    pub slots: Cell<[u8; POINTS_MAX]>,
    /// View points that evaluated themselves below the floor.
    pub point_floors: Cell<u64>,
    /// native_gate_view_triggers.
    pub trigger_mode: Cell<FilterMode>,
    /// Evaluations the trigger filter answered.
    pub trigger_blocked: Cell<u64>,
    /// Evaluations kept out, counted.
    pub filter_counts: FilterCounts,
    /// native_gate_view_ui.
    pub ui_mode: Cell<FilterMode>,
    /// Tests only: the evaluation's stack.
    pub ui_stack_override: Cell<Option<UiStackOverride>>,
    /// native_gate_view_rows.
    pub rows_armed: Flag,
    /// Diagnostic rows.
    pub rows: Rows,
    /// Set by the physics scenes: called before the latch's refresh.
    pub before_refresh: Cell<Option<extern "C" fn(u64)>>,
    /// Set by the physics scenes: non-zero while the refresh must wait.
    pub refresh_hold: Cell<Option<extern "C" fn() -> c_int>>,
    /// Refreshes that waited (the scenes' status reads it).
    pub refresh_holds: Cell<u64>,
    /// Refreshes owed.
    pub refresh: Refresh,
    /// Set by a factions session: called after a view point's re-parent.
    pub after_connect: Cell<Option<extern "C" fn(Opaque)>>,
    /// Phantom players.
    pub phantoms: Phantoms,
    /// Where view points come from.
    pub source: Source,
}

/// The module's state.
pub static STATE: State = State {
    mode: Cell::new(Mode::OFF),
    installed: Flag::new(false),
    active: AtomicI32::new(0),
    failures: AtomicI64::new(0),
    set_attention_override: Cell::new(None),
    arming: Arming {
        patched: Flag::new(false),
        restored: Flag::new(false),
        stage: Cell::new(CText::of(c"idle")),
        foreign: AtomicI64::new(0),
    },
    lock: Lock::new(),
    lock_ready: Flag::new(false),
    points: Cell::new([None; POINTS_MAX]),
    count: Cell::new(0),
    latched: Cell::new(0),
    ids: Cell::new([0; POINTS_MAX]),
    before: Before {
        points: Cell::new([None; POINTS_MAX]),
        zones: Cell::new([None; POINTS_MAX]),
        zone_ids: Cell::new([0; POINTS_MAX]),
        count: Cell::new(0),
        source: Cell::new(LatchSource::NONE),
        suits: Cell::new(0),
        followed: Cell::new(0),
        follow_latches: Cell::new(0),
        ids: Cell::new([0; POINTS_MAX]),
    },
    phantom_ships: PhantomShips {
        ships: Cell::new([None; PHANTOMS_MAX]),
        ids: Cell::new([0; PHANTOMS_MAX]),
        count: Cell::new(0),
    },
    tick: Cell::new(u64::MAX),
    depth: Cell::new(0),
    counts: Counts {
        frame_calls: Cell::new(0),
        frame_evaluations: Cell::new(0),
        frame_differ: Cell::new(0),
        frame_levels: Cell::new([0; LEVELS]),
        calls: Cell::new(0),
        evaluations: Cell::new(0),
        differ: Cell::new(0),
        first_differ: Cell::new(0),
        refreshes: Cell::new(0),
        latches: Cell::new(0),
        unreadable: Cell::new(0),
        refreshing: Cell::new(0),
    },
    page: Cell::new(None),
    sites: Sites {
        stub: Cell::new(None),
        connect_on: Flag::new(true),
        connect_calls: AtomicI64::new(0),
        connect_raises: AtomicI64::new(0),
        pin_copy: PinBuffer::new(),
    },
    loads: [const { Site::new() }; LOAD_SITES],
    hook_call: Site::new(),
    active_call: Site::new(),
    connect_call: Site::new(),
    slots: Cell::new([0; POINTS_MAX]),
    point_floors: Cell::new(0),
    trigger_mode: Cell::new(FilterMode::OFF),
    trigger_blocked: Cell::new(0),
    filter_counts: FilterCounts {
        trigger_counts: Cell::new([0; TRIGGERS]),
        ui_counts: Cell::new([0; UI_SCOPES]),
        ui_blocked: Cell::new(0),
        ui_local: Cell::new(0),
    },
    ui_mode: Cell::new(FilterMode::OFF),
    ui_stack_override: Cell::new(None),
    rows_armed: Flag::new(false),
    rows: Rows {
        ring: Cell::new([ChangeRow::EMPTY; ROWS_KEPT]),
        seen: Cell::new([SeenObject::EMPTY; OBJECTS_REMEMBERED]),
        count: AtomicI64::new(0),
        started: Flag::new(false),
        full: Cell::new(0),
        callers: Cell::new([CallerPair::EMPTY; CALLER_PAIRS]),
        caller_count: Cell::new(0),
        caller_other: Cell::new(0),
    },
    before_refresh: Cell::new(None),
    refresh_hold: Cell::new(None),
    refresh_holds: Cell::new(0),
    refresh: Refresh { owed: Cell::new(0), sector_moves: Cell::new(0) },
    after_connect: Cell::new(None),
    phantoms: Phantoms {
        routes: Cell::new([Route::EMPTY; PHANTOMS_MAX]),
        players: Cell::new(0),
        hop_ticks: Cell::new(0),
        stagger_ticks: Cell::new(0),
        zones: Cell::new([None; PHANTOMS_MAX]),
        moves: Cell::new(0),
        gone: Cell::new(0),
        lookup: Cell::new(Some(super::phantoms_arm::lookup_saved)),
    },
    source: Source {
        mode: Cell::new(SourceMode::PLAYER),
        armed: Flag::new(false),
        ship_misses: Cell::new(0),
        slot_mask: Cell::new(MASK_ALL),
        masked: Cell::new(0),
        nobody: Cell::new(0),
        nobody_mask: Cell::new(0),
    },
};
