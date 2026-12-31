//! Area jobs' limits, the deferred job's record (C's areaj_job, which the tests read through the pointer X4's
//! queue copies) and the row record (C's areaj_row).
use x4::data::{job_thread_manager, spatial_query};
use x4::{Address, AtomicI32, Cell};

/// The redirected QueueJob sites: the area job, the construction sequence, the probe's scan (C's AREAJ_SITES).
pub const SITES: usize = 3;
/// Index of the area job's site, the one whose job is deferred (C's &areaj_sites[0]).
pub const AREA_SITE: usize = 0;
/// Index of the probe's scan (`probe_scans`, perf/probe_helpers).
pub const PROBE_SITE: usize = 2;
/// The lockstep seed domain of the jobs' keys, "X4LAREAJ" (C's AREAJ_DOMAIN).
pub const DOMAIN: u64 = 0x5834_4c41_5245_414a;
/// A request's post is made this many ticks later (C's AREAJ_DEFER_TICKS): 20 s at 30 steps a second, 13 s at 46.
/// Half of the jobs take 12 ms, the longest seen on a slow PC 10.3 s; at 30 ticks everybody stood still for the rest.
pub const DEFER_TICKS: u64 = 600;
/// Jobs in flight at most (C's AREAJ_DEFER_MAX).
pub const DEFER_MAX: usize = 64;
/// Saves asked for and not reached yet, at most: a late join's, the autosave, a player's, a milestone's (C's
/// AREAJ_SAVES).
pub const SAVES: usize = 8;
/// The longest wait for a job at its release, in milliseconds (C's AREAJ_JOIN_MS).
pub const JOIN_MS: u32 = 30000;
/// The gate's stop reason when a job does not end in time (C's AREAJ_STOP_REASON).
pub const STOP_REASON: u32 = 259;
/// Bytes of a payload QueueJob copies (C's AREAJ_PAYLOAD).
pub const PAYLOAD_BYTES: usize = job_thread_manager::proposed::PAYLOAD_SIZE as usize;
/// Rows of released jobs kept for the UI thread (C's AREAJ_ROWS).
pub const ROWS: usize = 256;
/// Bytes of the query's result kept for the rows (C's sizeof job->result, 0x48).
pub const RESULT_BYTES: usize = spatial_query::proposed::RESULT_BYTES as usize;
/// The result's flag bytes, hashed (C's i < 2).
pub const RESULT_FLAG_BYTES: usize = spatial_query::proposed::RESULT_FLAG_BYTES as usize;
/// Where the result's transform starts inside it, hashed from there (C's i >= 8).
pub const RESULT_TRANSFORM_AT: usize =
    spatial_query::proposed::RESULT_TRANSFORM - spatial_query::proposed::RESULT;

/// A deferred job's state: free for a request (C's AREAJ_FREE).
pub const JOB_FREE: i32 = 0;
/// Queued on X4's job thread (C's AREAJ_QUEUED).
pub const JOB_QUEUED: i32 = 1;
/// Its body ran (C's AREAJ_DONE).
pub const JOB_DONE: i32 = 2;
/// Its body broke off (C's AREAJ_FAILED).
pub const JOB_FAILED: i32 = 3;

/// A deferred job (C's areaj_job): the request writes a free one (simulation thread), a job thread runs it, the
/// main thread releases it; `state` hands it over (Interlocked).
#[repr(C)]
pub struct Job {
    /// JOB_FREE, JOB_QUEUED, JOB_DONE or JOB_FAILED (Interlocked).
    pub state: AtomicI32,
    /// The request's tick.
    pub tick: Cell<u64>,
    /// The tick its post is made at.
    pub release: Cell<u64>,
    /// Its random stream (the request's key).
    pub key: Cell<u64>,
    /// The result's hash after the body (rows).
    pub hash: Cell<u64>,
    /// The request's place in its tick.
    pub ordinal: Cell<u32>,
    /// Microseconds the job took on its thread.
    pub us: Cell<u32>,
    /// The query's result after the body (rows: q=).
    pub result: Cell<[u8; RESULT_BYTES]>,
    /// X4's callback of the request (the area site's thunk).
    pub callback: Cell<Address>,
    /// The request's payload, copied.
    pub payload: Cell<[u8; PAYLOAD_BYTES]>,
    /// The payload handed to QueueJob: the job's own address at +0, zeros after.
    pub queued_payload: Cell<[u8; PAYLOAD_BYTES]>,
    /// The post's source, kept with a reference until the release.
    pub sector: Cell<Address>,
    /// The post's event.
    pub event: Cell<Address>,
    /// The post's time.
    pub time: Cell<f64>,
    /// 1 when the body's post was kept.
    pub posted: Cell<i32>,
}
x4::cell_struct!(Job {
    state,
    tick,
    release,
    key,
    hash,
    ordinal,
    us,
    result,
    callback,
    payload,
    queued_payload,
    sector,
    event,
    time,
    posted,
});

impl Job {
    /// A free job.
    pub const fn free() -> Self {
        Self {
            state: AtomicI32::new(JOB_FREE),
            tick: Cell::new(0),
            release: Cell::new(0),
            key: Cell::new(0),
            hash: Cell::new(0),
            ordinal: Cell::new(0),
            us: Cell::new(0),
            result: Cell::new([0; RESULT_BYTES]),
            callback: Cell::new(Address::NULL),
            payload: Cell::new([0; PAYLOAD_BYTES]),
            queued_payload: Cell::new([0; PAYLOAD_BYTES]),
            sector: Cell::new(Address::NULL),
            event: Cell::new(Address::NULL),
            time: Cell::new(0.0),
            posted: Cell::new(0),
        }
    }
}

/// A released job as its AREA_JOB_ROW tells it (C's areaj_row; written whole at a release).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JobRow {
    /// The request's tick.
    pub tick: u64,
    /// The tick its post was due.
    pub release: u64,
    /// The tick it was released at.
    pub done_tick: u64,
    /// The result's hash.
    pub hash: u64,
    /// The request's place in its tick.
    pub ordinal: u32,
    /// Microseconds the job took on its thread.
    pub us: u32,
    /// Microseconds the release waited for it (at most u32::MAX).
    pub wait_us: u32,
    /// 1 when its post was made or let go.
    pub posted: u8,
    /// 1 when its body broke off.
    pub failed: u8,
    /// A probe's scan, not an area job (Rust only).
    pub is_probe: bool,
    /// The query's result.
    pub result: [u8; RESULT_BYTES],
}

/// An empty row (C's memset(&r, 0, sizeof(r))).
pub const NO_ROW: JobRow = JobRow {
    tick: 0,
    release: 0,
    done_tick: 0,
    hash: 0,
    ordinal: 0,
    us: 0,
    wait_us: 0,
    posted: 0,
    failed: 0,
    is_probe: false,
    result: [0; RESULT_BYTES],
};
