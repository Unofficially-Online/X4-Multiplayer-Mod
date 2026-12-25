//! The tables (allocated once), the timing, the failure and the calling thread's X4 block (C: ppar_on,
//! ppar_us, ppar_fail, ppar_tls_here, ppar_tables), and the plain reads and writes of the tables' records.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64};

use x4::{Address, CText, Ordering, os, tls};

use super::state::STATE;
use super::types::{Group, Job, MAP, MAX_BATCHES, MAX_TASKS, Node, Rank, Slot, TOKENS, Task, Token};

/// Per-token lock-free coordination for helper-overlapped parallel list walking, batch hashing, and `walk_check` (`TOKENS + 1` slots).
#[repr(align(64))]
pub struct TokenAux {
    /// Non-zero while helpers may steal `walk_lists` batches for this token.
    pub walk_ready: AtomicU32,
    /// Next batch index to walk (`0..walk_total`).
    pub walk_next: AtomicU32,
    /// Number of batches walked.
    pub walk_done: AtomicU32,
    /// Total batches to walk in this pass.
    pub walk_total: AtomicU32,
    /// Walk outcome (`1` ok, `0` error/fault).
    pub walk_ok: AtomicU32,
    /// Non-zero while helpers may steal batch hashes for this token.
    pub hash_ready: AtomicU32,
    /// Next batch index to hash (`0..hash_total`).
    pub hash_next: AtomicU32,
    /// Number of batch hashes completed.
    pub hash_done: AtomicU32,
    /// Total batches to hash in this pass.
    pub hash_total: AtomicU32,
    /// Non-zero while helpers may steal `walk_check` batches for this token.
    pub check_ready: AtomicU32,
    /// Next batch index to verify (`0..check_total`).
    pub check_next: AtomicU32,
    /// Number of `walk_check` batches completed.
    pub check_done: AtomicU32,
    /// Total batches to verify in this pass.
    pub check_total: AtomicU32,
    /// Verification outcome (`1` ok, `0` mismatch/fault).
    pub check_ok: AtomicU32,
    /// Per-batch FNV-1a results written disjointly by helpers.
    pub hash_results: [AtomicU64; MAX_BATCHES],
}

impl TokenAux {
    /// Const-initialize one idle per-token coordination slot.
    const fn new() -> Self {
        Self {
            walk_ready: AtomicU32::new(0),
            walk_next: AtomicU32::new(0),
            walk_done: AtomicU32::new(0),
            walk_total: AtomicU32::new(0),
            walk_ok: AtomicU32::new(1),
            hash_ready: AtomicU32::new(0),
            hash_next: AtomicU32::new(0),
            hash_done: AtomicU32::new(0),
            hash_total: AtomicU32::new(0),
            check_ready: AtomicU32::new(0),
            check_next: AtomicU32::new(0),
            check_done: AtomicU32::new(0),
            check_total: AtomicU32::new(0),
            check_ok: AtomicU32::new(1),
            hash_results: [const { AtomicU64::new(0) }; MAX_BATCHES],
        }
    }
}

/// Per-token auxiliary work-stealing state (never reused while any helper holds `Token.refs > 0`).
pub static TOKEN_AUX: [TokenAux; TOKENS + 1] = [const { TokenAux::new() }; TOKENS + 1];

/// Return the `0..=TOKENS` slot index for token address `t`, or `None` for out-of-table test tokens.
#[inline]
pub fn token_index(t: Address) -> Option<usize> {
    let base = STATE.tokens.as_ptr() as usize;
    let addr = t.value();
    if addr < base {
        return None;
    }
    let off = addr - base;
    let stride = size_of::<Token>();
    if !off.is_multiple_of(stride) {
        return None;
    }
    let idx = off / stride;
    if idx <= TOKENS { Some(idx) } else { None }
}

/// The pass's tasks (`Task`), for a reader outside this module.
#[inline]
pub(crate) fn tasks_table() -> Address {
    Address::new(STATE.tables.tasks.get() as usize)
}

/// The tasks' portable keys (u64).
#[inline]
pub(crate) fn ids_table() -> Address {
    Address::new(STATE.tables.ids.get() as usize)
}

/// The keys' classes (u32).
#[inline]
pub(crate) fn classes_table() -> Address {
    Address::new(STATE.tables.klass.get() as usize)
}

/// Armed (an interlocked read, as C's InterlockedCompareExchange(&ppar_active, 0, 0)).
pub fn on() -> bool {
    STATE.active.compare_exchange(0, 0, Ordering::SeqCst, Ordering::SeqCst).unwrap_or_else(|now| now) != 0
}

/// The microseconds from `from` to `to` (performance counter counts); 0 when the clock runs back.
pub fn us(from: i64, to: i64) -> u64 {
    let mut frequency = STATE.frequency.get();
    if frequency == 0 {
        frequency = os::performance_frequency();
        STATE.frequency.set(frequency);
    }
    if frequency != 0 && to >= from {
        (to.wrapping_sub(from).wrapping_mul(1_000_000) / frequency) as u64
    } else {
        0
    }
}

/// A failure at `stage`: the gate stops at its next check.
pub fn fail(stage: CText) {
    STATE.stage.set(stage);
    STATE.counters.failures.fetch_add(1, Ordering::SeqCst);
}

/// A failure at a stage of the Rust parts.
pub fn fail_at(stage: &'static CStr) {
    fail(CText::of(stage));
}

/// The calling thread's X4 block (a test's stand-in when set; null: none).
pub fn tls_here() -> Address {
    match STATE.tests.tls.get() {
        Some(block) => Address::new(block() as usize),
        None => tls::x4_block(),
    }
}

/// `count` records of `T` committed and zeroed (null when Windows refuses).
fn table<T>(count: usize) -> *mut T {
    os::alloc(size_of::<T>() * count).map_or(core::ptr::null_mut(), |at| at.as_c().cast())
}

/// The tables there (allocated at the first ask, every one of them tried); false when one is missing.
pub fn tables() -> bool {
    let t = &STATE.tables;
    if !t.tasks.get().is_null() {
        return true;
    }
    t.tasks.set(table::<Task>(MAX_TASKS));
    t.task_heads.set(table::<Node>(MAX_TASKS));
    t.parent.set(table::<u32>(MAX_TASKS * 3));
    t.groups.set(table::<Group>(MAX_TASKS));
    t.map.set(table::<Slot>(MAP));
    t.ids.set(table::<u64>(MAX_TASKS));
    t.leaders.set(table::<*mut u8>(MAX_TASKS));
    t.ranks.set(table::<Rank>(MAX_TASKS));
    t.klass.set(table::<u32>(MAX_TASKS));
    if t.tasks.get().is_null()
        || t.task_heads.get().is_null()
        || t.parent.get().is_null()
        || t.groups.get().is_null()
        || t.map.get().is_null()
        || t.ids.get().is_null()
        || t.leaders.get().is_null()
        || t.klass.get().is_null()
        || t.ranks.get().is_null()
    {
        return false;
    }
    let parent = Address::new(t.parent.get() as usize);
    t.root_group.set(parent.offset(MAX_TASKS * size_of::<u32>()).as_c().cast());
    t.schedule.set(parent.offset(2 * MAX_TASKS * size_of::<u32>()).as_c().cast());
    true
}

/// Task `i`'s record in its table (C's `&ppar_tasks[i]`).
pub fn task_at(i: u32) -> Address {
    Address::new(STATE.tables.tasks.get() as usize).offset(i as usize * size_of::<Task>())
}

/// Task `i` (a plain read of C's `ppar_tasks[i]`).
pub fn task(i: u32) -> Task {
    task_at(i).load_plain::<Task>()
}

/// Task `i`'s link to the next task of its group.
pub fn task_next(i: u32) -> u32 {
    task_at(i).offset(core::mem::offset_of!(Task, next)).load_plain::<u32>()
}

/// Task `i`'s link set.
pub fn set_task_next(i: u32, next: u32) {
    task_at(i).offset(core::mem::offset_of!(Task, next)).store_plain::<u32>(next);
}

/// Task `i`'s portable key (C's `ppar_ids[i]`).
pub fn id(i: u32) -> u64 {
    Address::new(STATE.tables.ids.get() as usize).offset(i as usize * size_of::<u64>()).load_plain::<u64>()
}

/// Batch `b` of the pass (C's `ppar_jobs[b]`).
pub fn job(b: usize) -> Job {
    STATE.jobs.at(b)
}
