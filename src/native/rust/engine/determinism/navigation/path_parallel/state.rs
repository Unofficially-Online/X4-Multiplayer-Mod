//! What path parallel keeps (C's ppar_* variables). Arming, keyed arming and the restore on the UI thread;
//! the pass, its tables and timings on the pathing thread, the key and group stages' own entries on any
//! worker; the tokens and the counters interlocked. C reaches every field by its C name (c_api.rs). pbud_*,
//! ppass_manager, the tail timings and ppar_lists_event stay C's (path_parallel/c_shared.h).
use core::sync::atomic::{AtomicI32, AtomicI64};

use x4::patch::OwnPage;
use x4::{CText, Cell, Flag};

use super::types::{
    ALTS, AgentFn, Group, IdentityFn, JOB_EMPTY, Job, KEY_CHUNK, KEYED_MAX, MAP, MAX_BATCHES, Node,
    PAGE_SIZE, PAYLOAD, QueueFn, Rank, Slot, TOKEN_EMPTY, TOKENS, Task, TlsFn, Token, UpdateFn,
};

/// The deal file was not made yet.
pub const DEAL_NONE: u8 = 0;
/// The deal file is made: each write appends to it.
pub const DEAL_OPEN: u8 = 1;
/// Making the deal file failed: each write counts a failure.
pub const DEAL_FAILED: u8 = 2;
/// The deal file's path: the census record prefix (MAX_PATH units) and "deal.txt" (C's `WCHAR path[MAX_PATH +
/// 16]`).
pub const DEAL_PATH: usize = 260 + 16;

/// Path parallel's state (64-aligned through its tokens).
#[repr(C, align(16))]
pub struct State {
    /// The helpers' tokens; the last one is the pathing thread's own when every other is held (first:
    /// 64-aligned).
    pub tokens: Cell<[Token; TOKENS + 1]>,
    /// The helper's QueueJob payload (16-aligned: it follows the tokens; checked below).
    pub payload: Cell<[u8; PAYLOAD]>,
    /// Armed (interlocked; UI thread at arm and restore).
    pub active: AtomicI32,
    /// The module is installed.
    pub installed: Flag,
    /// The last restore put X4's wait back.
    pub restored: Flag,
    /// The wait's call holds ours.
    pub wait_installed: Flag,
    /// The groups' order (ORDER_*).
    pub order: Cell<i32>,
    /// The pathing thread is between the pass's first record and its wait.
    pub pass_open: Flag,
    /// The helpers armed.
    pub helpers: Cell<u32>,
    /// The batches recorded so far.
    pub count: Cell<u32>,
    /// The batches of the pass being run.
    pub pass_batches: Cell<u32>,
    /// Our page: +0 holds the wait's pointer (ppar_wait); found at the first arming, never freed.
    pub page: Cell<Option<OwnPage<PAGE_SIZE>>>,
    /// The wait's 8-byte word as X4 has it.
    pub wait_original: Cell<u64>,
    /// The wait's word with our call (through the page's slot).
    pub wait_patched: Cell<u64>,
    /// The keyed period P armed (0: X4's deal).
    pub keyed: Cell<u32>,
    /// This pass's period (pathing thread).
    pub now: Cell<u32>,
    /// The keyed test's alternative periods.
    pub alt: Cell<[u32; ALTS]>,
    /// The alternatives armed.
    pub alts: Cell<u32>,
    /// Steps per alternative.
    pub alt_every: Cell<u32>,
    /// The deal file every N steps (0: off).
    pub deal_every: Cell<u32>,
    /// The deal file: DEAL_NONE, DEAL_OPEN or DEAL_FAILED.
    pub deal_file: Cell<u8>,
    /// The deal file's path, made with it.
    pub deal_path: Cell<[u16; DEAL_PATH]>,
    /// The deal file's failed writes.
    pub deal_failures: Cell<u64>,
    /// The pass's batches.
    pub jobs: Cell<[Job; MAX_BATCHES]>,
    /// The pass's tasks.
    pub ntasks: Cell<u32>,
    /// The pass's groups.
    pub ngroups: Cell<u32>,
    /// The map's pass number (a slot of another epoch is empty).
    pub map_epoch: Cell<u32>,
    /// The map's index mask.
    pub map_mask: Cell<u32>,
    /// UpdateBatch's dt for this pass.
    pub dt: Cell<f32>,
    /// UpdateBatch's game time for this pass.
    pub time: Cell<f64>,
    /// The tables (allocated once).
    pub tables: Tables,
    /// The interlocked counters (any worker).
    pub counters: Counters,
    /// The pathing thread's counters and timings, after each pass.
    pub timings: Timings,
    /// The last arm step, or the failure that stops the gate (any thread).
    pub stage: Cell<CText>,
    /// Tasks per claimed piece of the key stage (tests: smaller pieces).
    pub key_chunk: Cell<u32>,
    /// What the C tests replace (all empty in the game).
    pub tests: TestHooks,
    /// gate.path_keyed armed once (C's function-static `set`).
    pub keyed_set: Flag,
    /// QueryPerformanceFrequency, read at the first timing (C's function-static `f`).
    pub frequency: Cell<i64>,
}

/// The tables allocated once (ppar_tables): the key stage writes each task's own entries from any worker, the
/// pathing thread the rest.
#[repr(C)]
pub struct Tables {
    /// The pass's tasks.
    pub tasks: Cell<*mut Task>,
    /// Each task's command list's sentinel node.
    pub task_heads: Cell<*mut Node>,
    /// The union-find parents (the start of one table of three).
    pub parent: Cell<*mut u32>,
    /// Each root's group (the second third).
    pub root_group: Cell<*mut u32>,
    /// The groups in run order (the last third).
    pub schedule: Cell<*mut u32>,
    /// The groups.
    pub groups: Cell<*mut Group>,
    /// The agent map.
    pub map: Cell<*mut Slot>,
    /// Each task's portable key.
    pub ids: Cell<*mut u64>,
    /// Each task's formation leader.
    pub leaders: Cell<*mut *mut u8>,
    /// The splice: the tasks with commands.
    pub ranks: Cell<*mut Rank>,
    /// path_lean: the class the key stage found with the task's key (u32::MAX: not handed over).
    pub klass: Cell<*mut u32>,
}

/// The interlocked counters (any worker).
#[repr(C)]
pub struct Counters {
    /// Failures: the gate stops.
    pub failures: AtomicI64,
    /// Helpers started.
    pub helper_starts: AtomicI64,
    /// Helpers that came after their pass.
    pub helper_late: AtomicI64,
    /// Groups run by helpers.
    pub helper_groups: AtomicI64,
    /// Groups run by the pathing thread.
    pub own_groups: AtomicI64,
    /// Helpers X4's queue refused.
    pub queue_refused: AtomicI64,
    /// The jobs' time, in microseconds.
    pub job_us_acc: AtomicI64,
    /// path_lean's hints.
    pub hints: AtomicI64,
    /// Cheap linear-model updates handled by the Rust fast path.
    pub fast_cheap_hits: AtomicI64,
    /// Cheap updates that fell back to X4's `navigation_agent.update`.
    pub fast_cheap_fallbacks: AtomicI64,
    /// Cheap formation updates handled via verified `UpdateFormationState` fast path.
    pub fast_cheap_form_hits: AtomicI64,
    /// Per-guard fallback counts (`fix:dock:mdl:frm:aux:fbk:f34:wp:ctx`).
    pub fast_cheap_fb: [AtomicI64; 9],
}

/// The pathing thread's counters and timings, after each pass.
#[repr(C)]
pub struct Timings {
    /// Passes run.
    pub passes: Cell<u64>,
    /// Batches run.
    pub batches: Cell<u64>,
    /// The last pass's time, in microseconds.
    pub last_pass_us: Cell<u64>,
    /// The last pass's jobs' time.
    pub last_job_us: Cell<u64>,
    /// The last pass's walk's time.
    pub last_walk_us: Cell<u64>,
    /// The last pass's splice's time.
    pub last_splice_us: Cell<u64>,
    /// The last pass's wait.
    pub last_wait_us: Cell<u64>,
    /// The passes' time.
    pub sum_pass_us: Cell<u64>,
    /// The jobs' time.
    pub sum_job_us: Cell<u64>,
    /// The walks' time.
    pub sum_walk_us: Cell<u64>,
    /// The splices' time.
    pub sum_splice_us: Cell<u64>,
    /// The waits' time.
    pub sum_wait_us: Cell<u64>,
    /// The longest pass.
    pub max_pass_us: Cell<u64>,
    /// The last pass's lists' time.
    pub last_lists_us: Cell<u64>,
    /// The last pass's keys' time.
    pub last_keys_us: Cell<u64>,
    /// The last pass's groups' time.
    pub last_groups_us: Cell<u64>,
    /// The lists' time.
    pub sum_lists_us: Cell<u64>,
    /// The keys' time.
    pub sum_keys_us: Cell<u64>,
    /// The groups' time.
    pub sum_groups_us: Cell<u64>,
    /// The members' order hash of the last pass.
    pub last_hash: Cell<u64>,
    /// The last pass's agents not in the map.
    pub last_unmapped: Cell<u64>,
    /// The last pass's members.
    pub last_members: Cell<u64>,
    /// The helpers that started during the last pass.
    pub last_joined: Cell<u64>,
    /// The step of the last pass (u64::MAX: none).
    pub last_tick: Cell<u64>,
    /// The last pass's groups.
    pub last_groups: Cell<u32>,
    /// The last pass's largest group.
    pub last_largest: Cell<u32>,
    /// The last pass's helpers queued.
    pub last_helpers: Cell<u32>,
    /// Passes without a free token.
    pub no_token: Cell<u32>,
    /// Passes run inline.
    pub inline_passes: Cell<u64>,
    /// Passes per alternative period.
    pub alt_passes: Cell<[u64; ALTS]>,
    /// Time per alternative period.
    pub alt_us: Cell<[u64; ALTS]>,
    /// The longest pass per alternative period.
    pub alt_max: Cell<[u64; ALTS]>,
    /// Full updates per alternative period.
    pub alt_full: Cell<[u64; ALTS]>,
    /// Time per keyed turn.
    pub turn_us: Cell<[u64; KEYED_MAX]>,
    /// Full updates per keyed turn.
    pub turn_full: Cell<[u32; KEYED_MAX]>,
    /// The last pass's full updates.
    pub last_full: Cell<u32>,
    /// The last pass's spliced tasks.
    pub spliced: Cell<u32>,
}

/// What the C tests replace (all empty in the game).
#[repr(C)]
pub struct TestHooks {
    /// Replaces the agent update.
    pub agent: Cell<Option<AgentFn>>,
    /// Replaces the calling thread's TLS block.
    pub tls: Cell<Option<TlsFn>>,
    /// Replaces QueueJob.
    pub queue: Cell<Option<QueueFn>>,
    /// An agent's portable key (0: none).
    pub identity: Cell<Option<IdentityFn>>,
    /// Replaces UpdateBatch.
    pub update: Cell<Option<UpdateFn>>,
}

/// The one state.
pub static STATE: State = State {
    tokens: Cell::new([TOKEN_EMPTY; TOKENS + 1]),
    payload: Cell::new([0; PAYLOAD]),
    active: AtomicI32::new(0),
    installed: Flag::new(false),
    restored: Flag::new(false),
    wait_installed: Flag::new(false),
    order: Cell::new(0),
    pass_open: Flag::new(false),
    helpers: Cell::new(0),
    count: Cell::new(0),
    pass_batches: Cell::new(0),
    page: Cell::new(None),
    wait_original: Cell::new(0),
    wait_patched: Cell::new(0),
    keyed: Cell::new(0),
    now: Cell::new(0),
    alt: Cell::new([0; ALTS]),
    alts: Cell::new(0),
    alt_every: Cell::new(0),
    deal_every: Cell::new(0),
    deal_file: Cell::new(DEAL_NONE),
    deal_path: Cell::new([0; DEAL_PATH]),
    deal_failures: Cell::new(0),
    jobs: Cell::new([JOB_EMPTY; MAX_BATCHES]),
    ntasks: Cell::new(0),
    ngroups: Cell::new(0),
    map_epoch: Cell::new(0),
    map_mask: Cell::new(MAP as u32 - 1),
    dt: Cell::new(0.0),
    time: Cell::new(0.0),
    tables: Tables {
        tasks: Cell::new(core::ptr::null_mut()),
        task_heads: Cell::new(core::ptr::null_mut()),
        parent: Cell::new(core::ptr::null_mut()),
        root_group: Cell::new(core::ptr::null_mut()),
        schedule: Cell::new(core::ptr::null_mut()),
        groups: Cell::new(core::ptr::null_mut()),
        map: Cell::new(core::ptr::null_mut()),
        ids: Cell::new(core::ptr::null_mut()),
        leaders: Cell::new(core::ptr::null_mut()),
        ranks: Cell::new(core::ptr::null_mut()),
        klass: Cell::new(core::ptr::null_mut()),
    },
    counters: Counters {
        failures: AtomicI64::new(0),
        helper_starts: AtomicI64::new(0),
        helper_late: AtomicI64::new(0),
        helper_groups: AtomicI64::new(0),
        own_groups: AtomicI64::new(0),
        queue_refused: AtomicI64::new(0),
        job_us_acc: AtomicI64::new(0),
        hints: AtomicI64::new(0),
        fast_cheap_hits: AtomicI64::new(0),
        fast_cheap_fallbacks: AtomicI64::new(0),
        fast_cheap_form_hits: AtomicI64::new(0),
        fast_cheap_fb: [const { AtomicI64::new(0) }; 9],
    },
    timings: Timings {
        passes: Cell::new(0),
        batches: Cell::new(0),
        last_pass_us: Cell::new(0),
        last_job_us: Cell::new(0),
        last_walk_us: Cell::new(0),
        last_splice_us: Cell::new(0),
        last_wait_us: Cell::new(0),
        sum_pass_us: Cell::new(0),
        sum_job_us: Cell::new(0),
        sum_walk_us: Cell::new(0),
        sum_splice_us: Cell::new(0),
        sum_wait_us: Cell::new(0),
        max_pass_us: Cell::new(0),
        last_lists_us: Cell::new(0),
        last_keys_us: Cell::new(0),
        last_groups_us: Cell::new(0),
        sum_lists_us: Cell::new(0),
        sum_keys_us: Cell::new(0),
        sum_groups_us: Cell::new(0),
        last_hash: Cell::new(0),
        last_unmapped: Cell::new(0),
        last_members: Cell::new(0),
        last_joined: Cell::new(0),
        last_tick: Cell::new(u64::MAX),
        last_groups: Cell::new(0),
        last_largest: Cell::new(0),
        last_helpers: Cell::new(0),
        no_token: Cell::new(0),
        inline_passes: Cell::new(0),
        alt_passes: Cell::new([0; ALTS]),
        alt_us: Cell::new([0; ALTS]),
        alt_max: Cell::new([0; ALTS]),
        alt_full: Cell::new([0; ALTS]),
        turn_us: Cell::new([0; KEYED_MAX]),
        turn_full: Cell::new([0; KEYED_MAX]),
        last_full: Cell::new(0),
        spliced: Cell::new(0),
    },
    stage: Cell::new(CText::of(c"idle")),
    key_chunk: Cell::new(KEY_CHUNK),
    tests: TestHooks {
        agent: Cell::new(None),
        tls: Cell::new(None),
        queue: Cell::new(None),
        identity: Cell::new(None),
        update: Cell::new(None),
    },
    keyed_set: Flag::new(false),
    frequency: Cell::new(0),
};

// The payload is 16-aligned as C's `__attribute__((aligned(16)))`: the state is 64-aligned and the tokens
// before it fill whole 64-byte lines.
const _: () = assert!(core::mem::offset_of!(State, payload) % 16 == 0);

/// Record the last arm step.
pub fn stage_set(stage: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(stage));
}

#[cfg(test)]
mod test_lock {
    extern crate std;
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    pub(in super::super) fn lock_state() -> std::sync::MutexGuard<'static, ()> {
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
pub(super) use test_lock::lock_state;
