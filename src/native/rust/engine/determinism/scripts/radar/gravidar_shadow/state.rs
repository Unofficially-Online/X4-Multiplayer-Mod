//! What gravidar shadow keeps. The window flags and the copy counters are Interlocked (any thread); install and
//! restore are the UI thread's; the table sizes, windows and verify counters are the MoveWorker's (the verify and
//! the kept C table write some of them by their C names, under the table's lock where C takes it).
use x4::patch::CodePage;
use x4::{Address, AtomicI32, AtomicI64, CText, Cell, Flag, OwnTable};

use super::types::{BUCKETS, Bucket, CENSUS, Census, LookupFn, PAGE_BYTES};

/// The census: the lookup's callers other than the refresh, any thread (Interlocked).
pub struct Watch {
    /// Callers seen, by (RVA, thread class).
    pub census: [Census; CENSUS],
    /// Lookups through the entry hook in an open window.
    pub entry_calls: AtomicI64,
    /// Of them, on the Gravidar thread.
    pub own: AtomicI64,
    /// On any other thread.
    pub foreign: AtomicI64,
    /// Foreign lookups that found an active unit.
    pub foreign_active: AtomicI64,
    /// Foreign callers that found no free census slot.
    pub census_full: AtomicI64,
    /// The Gravidar thread's TLS slot 0 (NULL: not found, its lookups count as foreign).
    pub gthread: Cell<Address>,
}

/// The verify of the copies (MoveWorker, after the Gravidar join; written by the kept C verify).
pub struct Verify {
    /// Verifies run.
    pub verifies: Cell<u64>,
    /// Copies read again and compared.
    pub verified: Cell<u64>,
    /// Copies that differed or could not be read.
    pub missed: Cell<u64>,
    /// The first missed ID.
    pub missed_id: Cell<u64>,
    /// Microseconds spent verifying.
    pub verify_us: Cell<u64>,
    /// Copies whose unit was no longer its ID's unit.
    pub gone: Cell<u64>,
}

/// The status row's counters: windows and table sizes (MoveWorker, the table's lock held), copies (Interlocked).
pub struct Counts {
    /// Windows opened.
    pub windows: Cell<u64>,
    /// Entries in this window's table.
    pub entries: Cell<u64>,
    /// Contact IDs copied in this window.
    pub ids: Cell<u64>,
    /// Most entries in one window.
    pub max_entries: Cell<u64>,
    /// Most IDs in one window.
    pub max_ids: Cell<u64>,
    /// Chunks of copies allocated.
    pub chunks: Cell<u64>,
    /// Lookups by the refresh inside a window.
    pub lookups: AtomicI64,
    /// Lookups answered with the stand-in unit.
    pub shadowed: AtomicI64,
    /// Copies taken on read.
    pub cors: AtomicI64,
    /// Copies taken on write.
    pub cows: AtomicI64,
    /// Copies taken before an active unit was replaced.
    pub replaced: AtomicI64,
    /// Pins of a replaced unit.
    pub pins: AtomicI64,
    /// Copies that could not be made (each stops the gate).
    pub failures: AtomicI64,
}

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// A window is open (Interlocked).
    pub open: AtomicI32,
    /// Hooks inside the window (Interlocked); the close waits for 0.
    pub active: AtomicI32,
    /// Our bytes may be at the sites (Interlocked): the copy helpers show X4's.
    pub patched: AtomicI32,
    /// The sites are ours (UI thread).
    pub installed: Flag,
    /// Production shadow verification gate: 1 in standalone synthetic tests (or when X4MP_GRAVIDAR_SHADOW_VERIFY=1),
    /// 0 in live production after `install()` so post-close COW marking and periodic verify scans are skipped.
    pub verify_on: AtomicI32,
    /// The sites were given back at the stop.
    pub restored: Flag,
    /// The stub page near the image, never freed.
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// The stub page's unwind entry was registered.
    pub unwind_added: Flag,
    /// The refresh's lookup call in the running image (set before the first patch).
    pub read_at: Cell<Address>,
    /// The create site in the running image.
    pub create_at: Cell<Address>,
    /// The lookup's entry in the running image.
    pub entry_at: Cell<Address>,
    /// Where install or restore stopped (a static text).
    pub stage: Cell<CText>,
    /// X4's lookup past the census: the trampoline (tests: a stand-in).
    pub original: Cell<Option<LookupFn>>,
    /// What the census entry runs: the trampoline (tests: a stand-in).
    pub entry_next: Cell<Option<LookupFn>>,
    /// X4's active unit vtable (tests: a stand-in).
    pub active_vt: Cell<Address>,
    /// The side table's buckets (allocated at install, never freed); the kept C links entries into them.
    pub table: Cell<Option<OwnTable<Bucket, BUCKETS>>>,
    /// The census.
    pub watch: Watch,
    /// The verify.
    pub verify: Verify,
    /// The counters.
    pub counts: Counts,
}

/// The module's state.
pub static STATE: State = State {
    open: AtomicI32::new(0),
    active: AtomicI32::new(0),
    patched: AtomicI32::new(0),
    installed: Flag::new(false),
    verify_on: AtomicI32::new(1),
    restored: Flag::new(false),
    page: Cell::new(None),
    unwind_added: Flag::new(false),
    read_at: Cell::new(Address::NULL),
    create_at: Cell::new(Address::NULL),
    entry_at: Cell::new(Address::NULL),
    stage: Cell::new(CText::of(c"off")),
    original: Cell::new(None),
    entry_next: Cell::new(None),
    active_vt: Cell::new(Address::NULL),
    table: Cell::new(None),
    watch: Watch {
        census: [const { Census::new() }; CENSUS],
        entry_calls: AtomicI64::new(0),
        own: AtomicI64::new(0),
        foreign: AtomicI64::new(0),
        foreign_active: AtomicI64::new(0),
        census_full: AtomicI64::new(0),
        gthread: Cell::new(Address::NULL),
    },
    verify: Verify {
        verifies: Cell::new(0),
        verified: Cell::new(0),
        missed: Cell::new(0),
        missed_id: Cell::new(0),
        verify_us: Cell::new(0),
        gone: Cell::new(0),
    },
    counts: Counts {
        windows: Cell::new(0),
        entries: Cell::new(0),
        ids: Cell::new(0),
        max_entries: Cell::new(0),
        max_ids: Cell::new(0),
        chunks: Cell::new(0),
        lookups: AtomicI64::new(0),
        shadowed: AtomicI64::new(0),
        cors: AtomicI64::new(0),
        cows: AtomicI64::new(0),
        replaced: AtomicI64::new(0),
        pins: AtomicI64::new(0),
        failures: AtomicI64::new(0),
    },
};

/// Set the stage text (C: gshadow_stage = "...").
pub fn stage_set(text: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(text));
}
