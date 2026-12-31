//! What world created keeps. The arm and the Lua calls run on the UI thread, the boundary and the seal on the main
//! thread; the hook runs on any thread (counters are atomics; the pending notes are taken under `pending_lock`, the
//! live table under `lock`, shared for lookups; the load's notes are appended lock-free).
use x4::sync::SrwLock;
use x4::{AtomicI32, AtomicI64, CText, Cell, GrowCells, OwnCells, OwnTable};

use super::c_api::Sink;
use super::types::{
    BATCH_MAP, CLASS_CACHE, Candidate, ClassEntry, FNV_BASIS, INDEX, LIVE, LOAD_NOTES, LOAD_STACKS, LOG,
    Live, LoadStack, MapSlot, NOTES, Note, PENDING, RowRecord,
};

/// The pending notes (two lists swapped at each boundary, each committed as far as a frame has needed).
pub type Notes = GrowCells<Note, NOTES>;
/// A live index (position + 1; 0 empty).
pub type Index = OwnTable<u32, INDEX>;
/// A per-frame map.
pub type Map = OwnTable<MapSlot, BATCH_MAP>;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The notes the hook appends to.
    pub pending: Cell<Option<Notes>>,
    /// The notes the last boundary took.
    pub batch: Cell<Option<Notes>>,
    /// Notes in `pending`.
    pub pending_count: Cell<u32>,
    /// Notes `pending` has memory for.
    pub pending_room: Cell<u32>,
    /// Notes `batch` has memory for.
    pub batch_room: Cell<u32>,
    /// Times a list got more memory.
    pub grown: Cell<u32>,
    /// The most notes of one frame.
    pub most: Cell<u32>,
    /// That frame.
    pub most_tick: Cell<u64>,
    /// C's created_pending_lock.
    pub pending_lock: SrwLock,
    /// The live identities, dense.
    pub live: Cell<Option<OwnTable<Live, LIVE>>>,
    /// Live entries.
    pub live_count: Cell<u32>,
    /// The index by runtime ID.
    pub by_runtime: Cell<Option<Index>>,
    /// The index by created ID.
    pub by_id: Cell<Option<Index>>,
    /// C's created_lock: the live table.
    pub lock: SrwLock,
    /// This frame's candidates.
    pub candidates: Cell<Option<OwnTable<Candidate, PENDING>>>,
    /// Runtime ID -> candidate position, this frame.
    pub parents: Cell<Option<Map>>,
    /// Key -> ordinals given, this frame.
    pub ordinals: Cell<Option<Map>>,
    /// The per-frame maps' stamp.
    pub stamp: Cell<u32>,
    /// Vtable -> kind.
    pub classes: Cell<[ClassEntry; CLASS_CACHE]>,
    /// The rows (only when armed with rows).
    pub ring: Cell<Option<OwnTable<RowRecord, LOG>>>,
    /// Rows written (absolute).
    pub row_cursor: AtomicI64,
    /// 1 once armed.
    pub armed: AtomicI32,
    /// 1 while frames are noted.
    pub recording: AtomicI32,
    /// 1 while rows are written.
    pub rows_armed: AtomicI32,
    /// 1 while AssignNewID's entry jumps to us.
    pub installed: Cell<i32>,
    /// 1 once the stop took the jump back.
    pub restored: Cell<i32>,
    /// AssignNewID's first word as X4 has it.
    pub original_word: Cell<u64>,
    /// The word with our jump.
    pub patched_word: Cell<u64>,
    /// Hook calls.
    pub calls: AtomicI64,
    /// Frame notes taken.
    pub noted: AtomicI64,
    /// Objects whose runtime ID could not be read.
    pub unreadable: AtomicI64,
    /// Notes a full pending table dropped.
    pub pending_overflow: AtomicI64,
    /// Boundaries resolved.
    pub frames: Cell<u64>,
    /// IDs given.
    pub assigned: Cell<u64>,
    /// Identities retired.
    pub retired: Cell<u64>,
    /// Objects made anew under an ID that took over its row of the world's sum.
    pub rows_again: Cell<u64>,
    /// Notes of objects gone by the boundary.
    pub transient: Cell<u64>,
    /// Notes of objects that are not Components.
    pub other: Cell<u64>,
    /// Notes of excluded classes.
    pub excluded: Cell<u64>,
    /// Components made on the main thread.
    pub foreign_main: Cell<u64>,
    /// Components made on another thread.
    pub foreign_other: Cell<u64>,
    /// IDs given with the orphan parent.
    pub orphans: Cell<u64>,
    /// Macros that could not be read.
    pub macro_unknown: Cell<u64>,
    /// Candidates keyed by their parent connection's name.
    pub connected: Cell<u64>,
    /// Salts tried again.
    pub rehash: Cell<u64>,
    /// Notes of imported objects.
    pub imported: Cell<u64>,
    /// Notes of objects already named.
    pub duplicate: Cell<u64>,
    /// The last tick resolved.
    pub last_tick: Cell<u64>,
    /// The fold of every assignment and retirement.
    pub digest: Cell<u64>,
    /// IDs given by the last resolve.
    pub last_assigned: Cell<u32>,
    /// The live table's peak.
    pub peak: Cell<u32>,
    /// Where it stands (a text literal).
    pub stage: Cell<CText>,
    /// The load's notes.
    pub load: Cell<Option<OwnCells<Note, LOAD_NOTES>>>,
    /// 1 once the load notes are armed.
    pub load_armed: AtomicI32,
    /// 1 while the load is noted.
    pub load_recording: AtomicI32,
    /// Load notes appended.
    pub load_noted: AtomicI64,
    /// Load notes dropped.
    pub load_overflow: AtomicI64,
    /// The load's candidates.
    pub load_candidates: Cell<u64>,
    /// The load's candidates of other threads.
    pub load_foreign: Cell<u64>,
    /// Objects of the join save left without an ID: the session has them without one.
    pub load_unkeyed: Cell<u64>,
    /// The first four classes of those: class, objects.
    pub load_unkeyed_by: Cell<[(u32, u32); 4]>,
    /// IDs the seal gave.
    pub load_assigned: Cell<u64>,
    /// Threads the load's candidates came from.
    pub load_threads: Cell<u32>,
    /// 1 once the seal resolved the load.
    pub load_done: Cell<i32>,
    /// 1 when the load's set was skipped.
    pub load_skipped: Cell<i32>,
    /// The load stacks (diagnostic).
    pub load_stack: Cell<Option<OwnCells<LoadStack, LOAD_STACKS>>>,
    /// The lowest runtime ID that records its stack (1: a ring of the last notes).
    pub load_stack_min: Cell<u64>,
    /// Load stacks appended.
    pub load_stack_n: AtomicI32,
    /// The resolve's load-created objects (the first of the compacted load notes).
    pub load_chosen: Cell<u32>,
    /// Where the load stacks are written.
    pub stack_sink: Cell<Option<Sink>>,
}

/// The one state.
pub static STATE: State = State {
    pending: Cell::new(None),
    batch: Cell::new(None),
    pending_count: Cell::new(0),
    pending_room: Cell::new(0),
    batch_room: Cell::new(0),
    grown: Cell::new(0),
    most: Cell::new(0),
    most_tick: Cell::new(0),
    pending_lock: SrwLock::new(),
    live: Cell::new(None),
    live_count: Cell::new(0),
    by_runtime: Cell::new(None),
    by_id: Cell::new(None),
    lock: SrwLock::new(),
    candidates: Cell::new(None),
    parents: Cell::new(None),
    ordinals: Cell::new(None),
    stamp: Cell::new(0),
    classes: Cell::new([ClassEntry::EMPTY; CLASS_CACHE]),
    ring: Cell::new(None),
    row_cursor: AtomicI64::new(0),
    armed: AtomicI32::new(0),
    recording: AtomicI32::new(0),
    rows_armed: AtomicI32::new(0),
    installed: Cell::new(0),
    restored: Cell::new(0),
    original_word: Cell::new(0),
    patched_word: Cell::new(0),
    calls: AtomicI64::new(0),
    noted: AtomicI64::new(0),
    unreadable: AtomicI64::new(0),
    pending_overflow: AtomicI64::new(0),
    frames: Cell::new(0),
    assigned: Cell::new(0),
    retired: Cell::new(0),
    rows_again: Cell::new(0),
    transient: Cell::new(0),
    other: Cell::new(0),
    excluded: Cell::new(0),
    foreign_main: Cell::new(0),
    foreign_other: Cell::new(0),
    orphans: Cell::new(0),
    macro_unknown: Cell::new(0),
    connected: Cell::new(0),
    rehash: Cell::new(0),
    imported: Cell::new(0),
    duplicate: Cell::new(0),
    last_tick: Cell::new(0),
    digest: Cell::new(FNV_BASIS),
    last_assigned: Cell::new(0),
    peak: Cell::new(0),
    stage: Cell::new(CText::of(c"idle")),
    load: Cell::new(None),
    load_armed: AtomicI32::new(0),
    load_recording: AtomicI32::new(0),
    load_noted: AtomicI64::new(0),
    load_overflow: AtomicI64::new(0),
    load_candidates: Cell::new(0),
    load_foreign: Cell::new(0),
    load_unkeyed: Cell::new(0),
    load_unkeyed_by: Cell::new([(0, 0); 4]),
    load_assigned: Cell::new(0),
    load_threads: Cell::new(0),
    load_done: Cell::new(0),
    load_skipped: Cell::new(0),
    load_stack: Cell::new(None),
    load_stack_min: Cell::new(0),
    load_stack_n: AtomicI32::new(0),
    load_chosen: Cell::new(0),
    stack_sink: Cell::new(None),
};
