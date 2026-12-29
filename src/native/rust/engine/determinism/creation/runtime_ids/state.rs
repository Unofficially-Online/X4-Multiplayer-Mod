//! What the runtime IDs keep. The arm and the Lua calls run on the UI thread, the seal and the boundary on the main
//! thread; allocations and removals come from any thread (counters are atomics; the lists and the map's fields are
//! written under X4's map lock, the caller table and the open tick row under `callers_lock`).
use x4::c::Opaque;
use x4::sync::SrwLock;
use x4::{Address, AtomicI32, AtomicI64, AtomicU32, CText, Cell};

use super::c_api;
use super::sites::{BODY_COUNT, BODY_PINS, SITE_COUNT, SITES};
use super::types::{
    AssignFn, BLOCK_COUNT, BODY_PENDING, BUCKETS, BodyPin, CALLERS, CALLERS_LATE, Caller, Counts, LocalList,
    REMOVE_RING, ROUTE_COUNT, ROW_RING, RemoveFn, RemoveRecord, SiteRow, TickRow,
};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// Reuse of the map in another gate copy was requested.
    pub again_on: Cell<i32>,
    /// Low slots returned to the main menu.
    pub low_given: Cell<u32>,
    /// Low slots the menu's list still had in front at this start.
    pub low_room: Cell<u32>,
    /// Old entries still present when the map was inspected.
    pub again_used: Cell<u32>,
    /// Additional blocks detached from the old map.
    pub again_blocks: Cell<u32>,
    /// The launcher requested removal of prior session entries.
    pub again_evict: Cell<i32>,
    /// Old entries removed during the most recent cleanup.
    pub again_evicted: Cell<u32>,
    /// The banks detached from the old map, until the local lists or X4's heap have them.
    pub spare: [Cell<Address>; BLOCK_COUNT as usize],
    /// How many of them were used again or freed.
    pub spare_back: Cell<u32>,
    /// MODE_OFF, MODE_OBSERVE or MODE_SET (set by the arm).
    pub mode: Cell<i32>,
    /// 1 while Remove's entry is patched.
    pub installed: Cell<i32>,
    /// 1 once the stop took the patch back.
    pub restored: Cell<i32>,
    /// 1 from the first live frame on (main thread).
    pub sealed: Cell<i32>,
    /// The agreed head (0: observe).
    pub base: Cell<u32>,
    /// The head before the arm moved it.
    pub head_before: Cell<u32>,
    /// The freed slots the arm cut off the list.
    pub cut: Cell<u32>,
    /// The fresh slots the arm skipped.
    pub skipped: Cell<u32>,
    /// Slots below the agreed head the seal found on the list.
    pub below_base: Cell<u32>,
    /// Highest shared head seen at a boundary, including the hot join snapshot.
    pub high: Cell<u32>,
    /// Number of frees in that epoch.
    pub free_last: Cell<u32>,
    /// Shared frees in the current epoch.
    pub free_count: Cell<u32>,
    /// Most recently finished free-set epoch.
    pub free_epoch: Cell<u64>,
    /// Rolling digest of completed free sets.
    pub free_digest: Cell<u64>,
    /// Order-independent key sum for that epoch.
    pub free_sum: Cell<u64>,
    /// Shared slots freed since arming.
    pub free_total: Cell<u64>,
    /// Test allowance after the seal, zero when absent.
    pub limit_after: Cell<u32>,
    /// Last permitted shared head.
    pub limit: Cell<u32>,
    /// The map's counters at the arm.
    pub before: Cell<Counts>,
    /// The map's counters at the last seal or boundary.
    pub now: Cell<Counts>,
    /// Remove's entry word as X4 has it.
    pub original_word: Cell<u64>,
    /// Remove's entry word with our jump.
    pub patched_word: Cell<u64>,
    /// The boundaries' next IDs folded (main thread).
    pub digest: Cell<u64>,
    /// Boundaries counted.
    pub frames_done: Cell<u64>,
    /// The ID the next shared allocation gets, at the last seal or boundary.
    pub next_id: Cell<u64>,
    /// The saved map's fold: the sum of the pairs' mixes.
    pub map_sum: Cell<u64>,
    /// The lowest runtime ID of the saved map.
    pub map_min: Cell<u64>,
    /// The highest runtime ID of the saved map.
    pub map_max: Cell<u64>,
    /// The load-created identities' fold.
    pub load_sum: Cell<u64>,
    /// The saved map's pairs.
    pub map_count: Cell<u32>,
    /// The saved map's runtime IDs with a generation.
    pub map_generations: Cell<u32>,
    /// The load-created identities.
    pub load_count: Cell<u32>,
    /// The saved map's fold by saved ID bucket.
    pub buckets: Cell<[u32; BUCKETS]>,
    /// Failures (any thread); a boundary with any stops the gate.
    pub failures: AtomicI64,
    /// Freed shared slots taken off the tail again.
    pub dropped: AtomicI64,
    /// Callers the table had no room for.
    pub caller_overflow: AtomicI64,
    /// 1 while the Remove hook corrects the list.
    pub active: AtomicI32,
    /// The step that refused or failed, for the status row.
    pub stage: Cell<CText>,
    /// Tests only: replaces Remove's original.
    pub remove_native: Cell<Option<RemoveFn>>,
    /// Tests only: replaces AssignNewID's original.
    pub assign_native: Cell<Option<AssignFn>>,
    /// Tests only: replaces SMem::Allocate.
    pub allocate_native: Cell<Option<extern "C" fn(usize) -> Opaque>>,
    /// Tests only: replaces X4's free.
    pub free_native: Cell<Option<extern "C" fn(Opaque)>>,
    /// 1 while the local lists take allocations.
    pub local_on: AtomicI32,
    /// Nonzero while the probe's frame runs (written by the probe's modules).
    pub probe_frame: AtomicI32,
    /// The thread in a call this client makes alone for its own view; 0 none.
    pub scope_thread: AtomicU32,
    /// 1 once the local lists' blocks exist.
    pub local_built: Cell<i32>,
    /// The local lists by route (shared unused), under X4's map lock.
    pub local: [LocalList; ROUTE_COUNT],
    /// The local lists at the last seal or boundary.
    pub local_now: [LocalList; ROUTE_COUNT],
    /// The site table as C's tests read it.
    pub sites: Cell<[SiteRow; SITE_COUNT]>,
    /// The routed bodies' pins as C's tests read them.
    pub local_bodies: Cell<[BodyPin; BODY_COUNT]>,
    /// The caller table, under `callers_lock`.
    pub callers: [Caller; CALLERS],
    /// The lock of the caller table and the open tick row.
    pub callers_lock: SrwLock,
    /// Used entries of the caller table.
    pub caller_count: Cell<u32>,
    /// Most recent new callers in each hash bucket.
    pub callers_late: [Caller; CALLERS_LATE],
    /// Occupied late buckets.
    pub caller_late_count: Cell<u32>,
    /// Earlier keys displaced from the late buckets.
    pub caller_late_replaced: Cell<u64>,
    /// The removal rows' ring (writers take one slot each).
    pub remove_ring: [RemoveRecord; REMOVE_RING],
    /// Removal rows written.
    pub remove_rows: AtomicI64,
    /// 1 while removals are noted.
    pub removes_on: AtomicI32,
    /// The removals of the current tick.
    pub remove_seq: AtomicI64,
    /// The tick the next removals belong to.
    pub remove_tick: Cell<u64>,
    /// 1 while a UI element's attention change takes local IDs.
    pub ui_elements_on: Cell<i32>,
    /// Allocations the UI element rule routed.
    pub ui_element_allocs: AtomicI64,
    /// Numbers the UI's own listeners took in the load, before the seal.
    pub load_ui_calls: AtomicI64,
    /// Maps of space (the cockpit's radar, a menu's map) the load made for this PC's display, before the seal.
    pub load_maps: AtomicI64,
    /// UI element stacks whose object could not be read.
    pub ui_element_misses: AtomicI64,
    /// SetAttention's object on this stack (tests replace it).
    pub setatt_object: Cell<Option<extern "C" fn() -> Opaque>>,
    /// The joiner's objects whose bodies take the view list.
    pub body_pending: Cell<[Opaque; BODY_PENDING]>,
    /// Each pending object's bodies made so far (bit 1 first, bit 2 second).
    pub body_mask: [AtomicI32; BODY_PENDING],
    /// Pending objects.
    pub body_pending_n: AtomicI32,
    /// Bodies routed to the view list.
    pub body_routed: AtomicI64,
    /// Body stacks whose owner could not be read.
    pub body_misses: AtomicI64,
    /// The owner of the body made under a return (tests replace it).
    pub body_owner: Cell<Option<extern "C" fn(u32) -> Opaque>>,
    /// The cue path's pins: 0 unchecked, 1 good, -1 bad.
    pub cue_pins_checked: Cell<i32>,
    /// The AI path's pins: 0 unchecked, 1 good, -1 bad.
    pub ai_pins_checked: Cell<i32>,
    /// 1 while shared allocations go into tick rows.
    pub rows_on: Cell<i32>,
    /// The open tick row, under `callers_lock`.
    pub row_open: TickRow,
    /// The closed tick rows.
    pub row_ring: [TickRow; ROW_RING],
    /// Tick rows closed.
    pub rows: AtomicI64,
    /// An observer of every assignment's route and ID (determinism/random/present_rng.h sets it).
    pub assign_observer: Cell<Option<extern "C" fn(u32, u64)>>,
    /// The caller table as the probe's pass lists it.
    pub caller_snap: [Caller; CALLERS + CALLERS_LATE],
    /// Index of the first late entry in the current pass.
    pub caller_snap_late: Cell<u32>,
    /// Entries in the pass's copy.
    pub caller_snap_count: Cell<u32>,
    /// The row the pass expects next; u32::MAX outside a pass.
    pub caller_snap_next: Cell<u32>,
    /// native_gate_again_foreign (map_again's floor): 1 asked, 2 the head path ran, 3 the floor path ran.
    pub again_foreign: Cell<i32>,
    /// The free-list head before << 32 | the base the rebuild started from (0: refused).
    pub floor_heads: Cell<u64>,
}

/// The one instance.
pub static STATE: State = State {
    again_on: Cell::new(0),
    low_given: Cell::new(0),
    low_room: Cell::new(0),
    again_used: Cell::new(0),
    again_blocks: Cell::new(0),
    again_evict: Cell::new(0),
    again_evicted: Cell::new(0),
    spare: [const { Cell::new(Address::NULL) }; BLOCK_COUNT as usize],
    spare_back: Cell::new(0),
    mode: Cell::new(0),
    installed: Cell::new(0),
    restored: Cell::new(0),
    sealed: Cell::new(0),
    base: Cell::new(0),
    head_before: Cell::new(0),
    cut: Cell::new(0),
    skipped: Cell::new(0),
    below_base: Cell::new(0),
    high: Cell::new(0),
    free_last: Cell::new(0),
    free_count: Cell::new(0),
    free_epoch: Cell::new(0),
    free_digest: Cell::new(0),
    free_sum: Cell::new(0),
    free_total: Cell::new(0),
    limit_after: Cell::new(0),
    limit: Cell::new(super::usage::LIMIT),
    before: Cell::new(Counts { inserts: 0, live: 0, free: 0, head: 0, tail: 0, generation: 0, pad: 0 }),
    now: Cell::new(Counts { inserts: 0, live: 0, free: 0, head: 0, tail: 0, generation: 0, pad: 0 }),
    original_word: Cell::new(0),
    patched_word: Cell::new(0),
    digest: Cell::new(0),
    frames_done: Cell::new(0),
    next_id: Cell::new(0),
    map_sum: Cell::new(0),
    map_min: Cell::new(0),
    map_max: Cell::new(0),
    load_sum: Cell::new(0),
    map_count: Cell::new(0),
    map_generations: Cell::new(0),
    load_count: Cell::new(0),
    buckets: Cell::new([0; BUCKETS]),
    failures: AtomicI64::new(0),
    dropped: AtomicI64::new(0),
    caller_overflow: AtomicI64::new(0),
    active: AtomicI32::new(0),
    stage: Cell::new(CText::of(c"idle")),
    remove_native: Cell::new(None),
    assign_native: Cell::new(None),
    allocate_native: Cell::new(None),
    free_native: Cell::new(None),
    local_on: AtomicI32::new(0),
    probe_frame: AtomicI32::new(0),
    scope_thread: AtomicU32::new(0),
    local_built: Cell::new(0),
    local: [const { LocalList::new() }; ROUTE_COUNT],
    local_now: [const { LocalList::new() }; ROUTE_COUNT],
    sites: Cell::new(SITES),
    local_bodies: Cell::new(BODY_PINS),
    callers: [const { Caller::new() }; CALLERS],
    callers_lock: SrwLock::new(),
    caller_count: Cell::new(0),
    callers_late: [const { Caller::new() }; CALLERS_LATE],
    caller_late_count: Cell::new(0),
    caller_late_replaced: Cell::new(0),
    remove_ring: [const { RemoveRecord::new() }; REMOVE_RING],
    remove_rows: AtomicI64::new(0),
    removes_on: AtomicI32::new(0),
    remove_seq: AtomicI64::new(0),
    remove_tick: Cell::new(0),
    ui_elements_on: Cell::new(0),
    ui_element_allocs: AtomicI64::new(0),
    load_ui_calls: AtomicI64::new(0),
    load_maps: AtomicI64::new(0),
    ui_element_misses: AtomicI64::new(0),
    setatt_object: Cell::new(Some(c_api::setatt_object_native)),
    body_pending: Cell::new([Opaque::NULL; BODY_PENDING]),
    body_mask: [const { AtomicI32::new(0) }; BODY_PENDING],
    body_pending_n: AtomicI32::new(0),
    body_routed: AtomicI64::new(0),
    body_misses: AtomicI64::new(0),
    body_owner: Cell::new(Some(c_api::body_owner_native)),
    cue_pins_checked: Cell::new(0),
    ai_pins_checked: Cell::new(0),
    rows_on: Cell::new(0),
    row_open: TickRow::new(),
    row_ring: [const { TickRow::new() }; ROW_RING],
    rows: AtomicI64::new(0),
    assign_observer: Cell::new(None),
    caller_snap: [const { Caller::new() }; CALLERS + CALLERS_LATE],
    caller_snap_late: Cell::new(0),
    caller_snap_count: Cell::new(0),
    caller_snap_next: Cell::new(u32::MAX),
    again_foreign: Cell::new(0),
    floor_heads: Cell::new(0),
};
