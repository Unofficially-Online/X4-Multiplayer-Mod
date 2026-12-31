//! What area jobs keep. The site table stays C (area_jobs/c_shared.h). Requests write on the simulation thread,
//! job threads run the deferred jobs, the main thread releases them, the UI thread arms, stops and reads rows;
//! the tests set every field.
use x4::{Address, AtomicI32, AtomicI64, CText, Cell, ThreadLocal};

use super::c_api::{BodyFn, JobFn, PostFn};
use super::types::{DEFER_MAX, Job, JobRow, NO_ROW, ROWS, SAVES};

/// Area jobs' state (C's areaj_* variables).
#[repr(C, align(16))]
pub struct State {
    /// Why a site is not in ("-" none; UI thread at arm).
    pub why: Cell<CText>,
    /// Jobs passed on to X4 (any thread, Interlocked).
    pub forwarded: AtomicI64,
    /// Jobs that broke off (any thread, Interlocked).
    pub failed: AtomicI64,
    /// The requests' place in the current tick (simulation thread, Interlocked).
    pub ordinal: AtomicI32,
    /// The tick the places count in (simulation thread; u64::MAX none yet).
    pub tick: Cell<u64>,
    /// Tests: in place of the job's thunk.
    pub job_test: Cell<Option<JobFn>>,
    /// The deferred jobs (requests on the simulation thread, job threads, releases on the main thread).
    pub jobs: [Job; DEFER_MAX],
    /// The released jobs' rows (written by the main thread at a release, read by the UI thread).
    pub rows: [Cell<JobRow>; ROWS],
    /// Rows written (main thread, Interlocked).
    pub row_head: AtomicI64,
    /// Rows read (UI thread, Interlocked).
    pub row_tail: AtomicI64,
    /// The area job is deferred (native_gate_area_jobs_defer; UI thread).
    pub defer_on: Cell<i32>,
    /// The area body's post site goes through our page (the kept C install).
    pub post_installed: Cell<i32>,
    /// The ticks of the saves asked for (0: none; written by the UI thread, read by the main thread).
    pub saves: Cell<[u64; SAVES]>,
    /// Requests deferred (simulation thread).
    pub deferred: Cell<u64>,
    /// Jobs released (main thread).
    pub released: Cell<u64>,
    /// Releases that waited for their job (main thread).
    pub waits: Cell<u64>,
    /// Microseconds those releases waited, in all (main thread).
    pub wait_us: Cell<u64>,
    /// The longest of those waits, in microseconds (main thread).
    pub wait_max_us: Cell<u64>,
    /// Jobs answered behind a save's step or at X4's quit (main thread).
    pub at_save: Cell<u64>,
    /// Requests run at once because every job was in flight (simulation thread).
    pub full: Cell<u64>,
    /// Deferred jobs whose body broke off (job threads, Interlocked).
    pub bg_failed: AtomicI64,
    /// Posts kept for their release (job threads, Interlocked).
    pub posts_kept: AtomicI64,
    /// Why deferral is off or stopped ("-" none).
    pub defer_why: Cell<CText>,
    /// The own page the post site calls through (the kept C install allocates it once).
    pub page: Cell<Address>,
    /// The five bytes the kept C install wrote at the post site.
    pub post_patched: Cell<[u8; 5]>,
    /// Tests: in place of PostEventDeferred.
    pub post_test: Cell<Option<PostFn>>,
    /// Tests: in place of the payload's body.
    pub body_test: Cell<Option<BodyFn>>,
    /// Test only: every deferred job of this client sleeps this long first, in milliseconds (Lua).
    pub slow_ms: Cell<u32>,
}

/// The one state.
pub static STATE: State = State {
    why: Cell::new(CText::of(c"-")),
    forwarded: AtomicI64::new(0),
    failed: AtomicI64::new(0),
    ordinal: AtomicI32::new(0),
    tick: Cell::new(u64::MAX),
    job_test: Cell::new(None),
    jobs: [const { Job::free() }; DEFER_MAX],
    rows: [const { Cell::new(NO_ROW) }; ROWS],
    row_head: AtomicI64::new(0),
    row_tail: AtomicI64::new(0),
    defer_on: Cell::new(0),
    post_installed: Cell::new(0),
    saves: Cell::new([0; SAVES]),
    deferred: Cell::new(0),
    released: Cell::new(0),
    waits: Cell::new(0),
    wait_us: Cell::new(0),
    wait_max_us: Cell::new(0),
    at_save: Cell::new(0),
    full: Cell::new(0),
    bg_failed: AtomicI64::new(0),
    posts_kept: AtomicI64::new(0),
    defer_why: Cell::new(CText::of(c"-")),
    page: Cell::new(Address::NULL),
    post_patched: Cell::new([0; 5]),
    post_test: Cell::new(None),
    body_test: Cell::new(None),
    slow_ms: Cell::new(0),
};

/// The deferred job this thread runs now (NULL: none) (C's __thread areaj_current).
pub static CURRENT: ThreadLocal<Address> = ThreadLocal::new(Address::NULL);
