//! OWN SUBSYSTEMS, step 2 (main's GO 15 Dec 13:23): the PARALLEL BANK WRITER. X4 publishes every component's motion
//! into its view-cache banks with one serial walk a step (U::Component::BuildCache from the frame update, 2.0-2.5 ms a
//! step at 155 ships, rd338f). Prototype: X4 walks the top of the tree (galaxy, clusters, sectors, zones) as before;
//! every BuildCache call at DEFER_DEPTH (the objects of a zone) is not run in place but recorded with a snapshot of
//! X4's specification stacks (walk.rs); after X4's pass returns, the recorded subtrees are built by our Rust walk on
//! X4's job threads and the frame thread, then joined before anything reads the bank (the swap comes later in slot 3).
//! Subtrees are disjoint (one writer per component); the ancestors' count-downs of removed one-shot entries are
//! applied on the frame thread after the join.
//! With X4MP_PIPE_VIEW=2 a zone with enough children is taken whole: the jobs write its objects too (zones.rs).
//! Switch X4MP_BANK_PAR (environment; this line has no phase plan): 0 off | 1 parallel writer (the default:
//! unset is 1) | 2 the same walk (the same deferral, order and writes) with no helper: every job on the frame thread.
//! Fields bw_* in the perf status row. Refused (X4's pass runs as is) when BuildCache's PropagateCacheFlags sites do not hold X4's direct call.
//! Release-line port of the bg line's writer (own-13): the verifier (X4MP_BANK_VERIFY, it needs the bg line's
//! own-motion site stubs) and the helper placement (X4MP_POOL_SPARE_SIBLING) stay on the bg line. An emptied
//! specification list is freed by the frame thread after the join, in X4's order (bw_freed; bw_leaked when not).
//! Leak-free by construction: a pass is X4's own while the world is not live and for SETTLE_TICKS after (a load,
//! Resync or join: bw_load_skips), and a subtree is deferred only while the specifications below the pass's deferred
//! subtrees fit the after-join queues (walk::admit; the others run X4's body in place: bw_handed_back).
mod asks;
pub(crate) mod chain;
pub(crate) mod speeds;
mod walk;
mod x4_needs;
pub(crate) mod zones;

use core::ffi::c_void;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{job_thread_manager, pathing_batch_job, thread_state};
use x4::{Cell, Row, guard, image, os, thread, tls};

use crate::perf::{orphans, pose_guard, step_breakdown};

use walk::{Resolved, SNAP_MAX, SnapEntry, Walk};
use x4_needs as n;

/// Depth of the deferred calls below the pass root (galaxy 0, cluster 1, sector 2, zone 3, object 4).
const DEFER_DEPTH: i64 = 4;
/// Deferred calls a pass can hold (more run in place).
const CAP: usize = 16384;
/// Snapshot entries a pass can hold.
const ARENA: usize = 1 << 16;
/// Snapshots a pass can hold.
const HEADS: usize = 8192;
/// Fewer jobs than this run directly on the frame thread when heavy subtrees exist (avoids wakeup/join tax).
const MIN_FORK: u32 = 16;
/// Fewer purely light jobs than this run directly on the frame thread (16..31 leaf jobs cost less than forking).
const MIN_FORK_LIGHT: u32 = 32;
/// Target deferred subtrees per helper thread when scaling helpers up to `HELPERS`.
const JOBS_PER_HELPER: u32 = 16;
/// Maximum X4 job threads asked to help (also capped to CPU physical/P-core topology via `auto_max_helpers`).
const HELPERS: u32 = 7;
/// Spin-wait iterations in `join()` before yielding the thread quantum with `SwitchToThread` (~35 us on Zen3/4).
const JOIN_SPINS: u32 = 1024;
/// Maximum batched light-job claim width per atomic `fetch_add` in `Work::take_chunk`.
const LIGHT_CHUNK_MAX: u32 = 8;
/// Gate ticks after the world turns live (a load, a Resync, a join) whose passes stay X4's own: the first pass
/// after a save load empties the load's one-shot lists (about 421,000 at bkL) all at once.
const SETTLE_TICKS: u64 = 2;

/// Same queue and thunk ABI as the path pass. QueueJob copies its payload.
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

/// Unread marker of the switches.
const UNREAD: u32 = u32::MAX;
/// X4MP_BANK_PAR.
static PAR: AtomicU32 = AtomicU32::new(UNREAD);
/// Frame-thread-only flag set while X4's outer pass runs: calls at `DEFER_DEPTH` are recorded (zero atomic fences).
static COLLECT: Cell<bool> = Cell::new(false);
/// Cached resolved X4 addresses for the active image base (refreshed once per image base).
static RESOLVED: Cell<Resolved> = Cell::new(Resolved::EMPTY);

/// The deferred calls (component, snapshot index, heavy subtree hint for LPT scheduling).
static JOBS: Cell<[(usize, u32, bool); CAP]> = Cell::new([(0, 0, false); CAP]);
/// Parallel claim permutation (heavy subtrees first, preserving each job's original index for deterministic free order).
static ORDER: Cell<[u32; CAP]> = Cell::new([0; CAP]);
/// Whether `ORDER` is populated for this parallel pass (`false` when all jobs are heavy or all light -> identity).
static USE_ORDER: Cell<bool> = Cell::new(false);
/// Number of heavy subtrees deferred this pass (drives work-weighted fork threshold and `ORDER` skip).
static HEAVY_COUNT: Cell<u32> = Cell::new(0);
/// Number deferred this pass.
static COUNT: Cell<u32> = Cell::new(0);
/// Snapshot entries.
static ARENA_E: Cell<[SnapEntry; ARENA]> = Cell::new([SnapEntry::EMPTY; ARENA]);
/// Arena entries used.
static ARENA_N: Cell<usize> = Cell::new(0);
/// Snapshots (start, len, total entries, marks set).
static SNAPS: Cell<[(u32, u32, u64, u64); HEADS]> = Cell::new([(0, 0, 0, 0); HEADS]);
/// Snapshots used.
static SNAPS_N: Cell<usize> = Cell::new(0);
/// Stack key of the last snapshot.
static LAST_KEY: Cell<u64> = Cell::new(0);
/// The pass's bank and time (read by every job).
static PASS: Cell<(u32, f64)> = Cell::new((0, 0.0));
/// The frame thread's four X4 thread words, copied into each helper for its batch.
static CONTEXT: Cell<[u64; 4]> = Cell::new([0; 4]);
/// Admission and claims of the current pass.
static WORK: Work = Work::new();
/// Pass generation (a late job of an old pass reads nothing).
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// Frame-thread-only per-pass defer accumulators (flushed once per pass into the shared atomics).
static PASS_DEFERRED: Cell<u64> = Cell::new(0);
/// Frame-thread-only per-pass gate-skip accumulator.
static PASS_GATE_SKIPS: Cell<u64> = Cell::new(0);
/// Frame-thread-only per-pass in-place accumulator.
static PASS_IN_PLACE: Cell<u64> = Cell::new(0);
/// Frame-thread-only per-pass snapshot accumulator.
static PASS_SNAPSHOTS: Cell<u64> = Cell::new(0);
/// Frame-thread-only per-pass handed-back accumulator.
static PASS_HANDED_BACK: Cell<u64> = Cell::new(0);

/// Counters (fields bw_*).
static PASSES: AtomicU64 = AtomicU64::new(0);
/// Calls at DEFER_DEPTH taken for the jobs.
static DEFERRED: AtomicU64 = AtomicU64::new(0);
/// Calls at DEFER_DEPTH whose gate was shut (X4's body would do nothing).
static GATE_SKIPS: AtomicU64 = AtomicU64::new(0);
/// Calls at DEFER_DEPTH run in place (a table full or no snapshot).
static IN_PLACE: AtomicU64 = AtomicU64::new(0);
/// Snapshots taken.
static SNAPSHOTS: AtomicU64 = AtomicU64::new(0);
/// Jobs run by the frame thread.
static OWNER: AtomicU64 = AtomicU64::new(0);
/// Jobs run by helpers.
static WORKER: AtomicU64 = AtomicU64::new(0);
/// Helpers queued on X4's job threads.
static QUEUED: AtomicU64 = AtomicU64::new(0);
/// Helpers that ran at least one job.
static USED: AtomicU64 = AtomicU64::new(0);
/// Specifications below the pass's deferred subtrees so far (the budget of `walk::admit`).
static BUDGET_USED: Cell<u64> = Cell::new(0);
/// The pass handed at least one subtree back to X4's body by the budget.
static BUDGET_HIT: Cell<bool> = Cell::new(false);
/// Subtrees handed back to X4's body in place by the budget (their lists freed by X4 at once).
static HANDED_BACK: AtomicU64 = AtomicU64::new(0);
/// Passes with at least one subtree handed back by the budget.
static HANDED_PASSES: AtomicU64 = AtomicU64::new(0);
/// The world was live at the last outermost pass (false: a load, Resync or join is under way).
static WAS_LIVE: Cell<bool> = Cell::new(false);
/// Gate tick before which passes stay X4's own (the settle after the world turned live).
static SETTLE_UNTIL: Cell<u64> = Cell::new(0);
/// Passes left to X4's own body because the world was not live or still settling (a load, Resync, join).
static LOAD_SKIPS: AtomicU64 = AtomicU64::new(0);
/// Passes, helpers or queue calls refused (X4 thread state not ready, no manager, queue failed).
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Passes run as X4's own because a PropagateCacheFlags site was not X4's direct call.
static SITE_REFUSALS: AtomicU64 = AtomicU64::new(0);
/// The writer's RVAs on the running build, checked once: 0 all mapped, k + 1 n::RVAS[k] is not (UNREAD before).
static UNMAPPED: AtomicU32 = AtomicU32::new(UNREAD);
/// Passes run as X4's own because an RVA of the writer is unmapped on the running build (it never reads one).
static UNMAPPED_REFUSALS: AtomicU64 = AtomicU64::new(0);
/// Time the frame thread waited for helpers after closing a pass, in raw QPC ticks (converted to ns in `fields`).
static JOIN_TICKS: AtomicU64 = AtomicU64::new(0);
/// Time from the end of X4's pass to the end of the join, in raw QPC ticks (converted to ns in `fields`).
static JOBS_TICKS: AtomicU64 = AtomicU64::new(0);
/// Outer pass clocks by mode (off, writer, unused (the bg line's verify), serial writer): passes.
static PASS_N: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The same passes' time by mode, in raw QPC ticks (converted to ns in `fields`).
static PASS_TICKS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// A setting's mode from its length `k` and first byte: `unset` when the key is unset (k 0), the digit 0..=`max`,
/// 0 for any other text.
fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// A switch's value, 0..=`max` (the environment at first use, see `mode_of`).
fn read(slot: &AtomicU32, key: &core::ffi::CStr, max: u8, unset: u32) -> u32 {
    match slot.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::perf::switches::setting(key, &mut text);
            let mode = mode_of(k, text[0], max, unset);
            slot.store(mode, Release);
            mode
        }
        m => m,
    }
}

/// X4MP_BANK_PAR: on by default (unset is 1, the parallel writer); '=0' turns it off.
#[inline]
fn par() -> u32 {
    read(&PAR, crate::perf::switches::BANK_PAR, 2, 1)
}

/// The first of `needs` that `mapped` does not hold, as its index + 1; 0 when every one is mapped.
fn first_unmapped(needs: &[(&str, u32)], mapped: impl Fn(u32) -> bool) -> u32 {
    needs.iter().position(|&(_, rva)| !mapped(rva)).map_or(0, |k| k as u32 + 1)
}

/// The running build's table maps every RVA of the writer (else it never arms; bw_status names the first missing).
#[inline]
fn rvas_mapped() -> bool {
    let mut u = UNMAPPED.load(Acquire);
    if u == UNREAD {
        u = first_unmapped(&n::RVAS, image::mapped);
        UNMAPPED.store(u, Release);
    }
    u == 0
}

/// Return cached resolved X4 addresses for the active image base, populating them once on first use.
#[inline]
fn resolved() -> Resolved {
    let base = image::base() as usize;
    let cached = RESOLVED.get();
    if cached.base == base && base != 0 {
        return cached;
    }
    let fresh = Resolved::load(base);
    RESOLVED.set(fresh);
    fresh
}

/// From the scope wrapper's BuildCache entry on the frame thread, before X4's body: true when the call was taken
/// (deferred, or X4's gate is shut so its body would do nothing) and X4's body must not run.
pub(crate) fn defer(component: usize, depth: i64) -> bool {
    if depth != DEFER_DEPTH || !COLLECT.get() {
        return depth == zones::DEPTH && COLLECT.get() && zones::take(component, &RESOLVED.get());
    }
    let res = RESOLVED.get();
    if !res.gate_open(component) {
        PASS_GATE_SKIPS.set(PASS_GATE_SKIPS.get() + 1);
        return true;
    }
    let n = COUNT.get();
    if n as usize >= CAP {
        PASS_IN_PLACE.set(PASS_IN_PLACE.get() + 1);
        return false;
    }
    // The queues after the join hold every removal of the deferred subtrees by construction: a subtree whose
    // specifications would not fit runs X4's own body here (X4 frees its lists and counts its ancestors down at once).
    let below = walk::specs_below(component);
    let Some(used) = walk::admit(BUDGET_USED.get(), below, walk::CAPACITY as u64) else {
        PASS_HANDED_BACK.set(PASS_HANDED_BACK.get() + 1);
        if !BUDGET_HIT.get() {
            BUDGET_HIT.set(true);
            HANDED_PASSES.fetch_add(1, Relaxed);
        }
        return false;
    };
    let (bank, now) = PASS.get();
    let key = res.stack_key();
    let mut index = SNAPS_N.get();
    if index == 0 || LAST_KEY.get() != key || zones::snapped_last() {
        let mut snap = [SnapEntry::EMPTY; SNAP_MAX];
        let start = ARENA_N.get();
        let Some((k, total, tcount)) = res.from_globals(now, &mut snap) else {
            PASS_IN_PLACE.set(PASS_IN_PLACE.get() + 1);
            return false;
        };
        zones::check(&snap[..k], total, tcount);
        if index >= HEADS || start + k > ARENA {
            PASS_IN_PLACE.set(PASS_IN_PLACE.get() + 1);
            return false;
        }
        for (j, e) in snap[..k].iter().enumerate() {
            ARENA_E.set_at(start + j, *e);
        }
        ARENA_N.set(start + k);
        SNAPS.set_at(index, (start as u32, k as u32, total, tcount));
        index += 1;
        SNAPS_N.set(index);
        LAST_KEY.set(key);
        zones::snapped_here();
        PASS_SNAPSHOTS.set(PASS_SNAPSHOTS.get() + 1);
    }
    let heavy = walk::is_heavy(component, bank, below);
    if heavy {
        HEAVY_COUNT.set(HEAVY_COUNT.get() + 1);
    }
    JOBS.set_at(n as usize, (component, (index - 1) as u32, heavy));
    zones::one(n as usize);
    COUNT.set(n + 1);
    BUDGET_USED.set(used);
    PASS_DEFERRED.set(PASS_DEFERRED.get() + 1);
    true
}

/// Flush the frame-thread-only per-pass defer counters once into the shared telemetry atomics.
#[inline]
fn flush_pass_counters() {
    let d = PASS_DEFERRED.get();
    if d != 0 {
        PASS_DEFERRED.set(0);
        DEFERRED.fetch_add(d, Relaxed);
    }
    let g = PASS_GATE_SKIPS.get();
    if g != 0 {
        PASS_GATE_SKIPS.set(0);
        GATE_SKIPS.fetch_add(g, Relaxed);
    }
    let p = PASS_IN_PLACE.get();
    if p != 0 {
        PASS_IN_PLACE.set(0);
        IN_PLACE.fetch_add(p, Relaxed);
    }
    let s = PASS_SNAPSHOTS.get();
    if s != 0 {
        PASS_SNAPSHOTS.set(0);
        SNAPSHOTS.fetch_add(s, Relaxed);
    }
    let h = PASS_HANDED_BACK.get();
    if h != 0 {
        PASS_HANDED_BACK.set(0);
        HANDED_BACK.fetch_add(h, Relaxed);
    }
}

/// From the scope wrapper around an outermost BuildCache pass on the frame thread: X4's pass (`call`), with the
/// writer around it when its switch is on.
pub(crate) fn outer(bank: u64, now: f64, call: impl FnOnce() -> u64) -> u64 {
    let start = os::performance_counter() as u64;
    // Fallback Move-phase close when WaitAndSwapBuffers (`background::finish`) is not installed.
    step_breakdown::end_move_at(start);
    super::step_parts::copies();
    let p = par();
    if p == 0 {
        let result = call();
        step_breakdown::record_bcache_qpc((os::performance_counter() as u64).wrapping_sub(start));
        return result;
    }
    if !rvas_mapped() {
        UNMAPPED_REFUSALS.fetch_add(1, Relaxed);
        let result = call();
        step_breakdown::record_bcache_qpc((os::performance_counter() as u64).wrapping_sub(start));
        return result;
    }
    if !settled(x4::gate::active() && !x4::gate::loading(), x4::gate::tick()) {
        LOAD_SKIPS.fetch_add(1, Relaxed);
        let result = call();
        step_breakdown::record_bcache_qpc((os::performance_counter() as u64).wrapping_sub(start));
        return result;
    }
    let tick = x4::gate::tick();
    if !orphans::first_pass(tick) {
        return orphans::direct(tick, call);
    }
    let res = resolved();
    let mode = if res.sites_plain() {
        if p == 2 { 3 } else { 1 }
    } else {
        SITE_REFUSALS.fetch_add(1, Relaxed);
        0
    };
    let result = match mode {
        1 => writer(bank as u32, now, &res, call, false),
        3 => writer(bank as u32, now, &res, call, true),
        _ => call(),
    };
    let elapsed = (os::performance_counter() as u64).wrapping_sub(start);
    PASS_N[mode].fetch_add(1, Relaxed);
    PASS_TICKS[mode].fetch_add(elapsed, Relaxed);
    step_breakdown::record_bcache_qpc(elapsed);
    result
}

/// The world is live (`live`: x4::gate::active and not loading) and has been for SETTLE_TICKS gate ticks: the writer
/// may take the pass; a load, Resync or join (not live) and its first ticks are X4's own passes.
fn settled(live: bool, tick: u64) -> bool {
    if !live {
        WAS_LIVE.set(false);
        return false;
    }
    if !WAS_LIVE.get() {
        WAS_LIVE.set(true);
        SETTLE_UNTIL.set(tick.saturating_add(SETTLE_TICKS));
    }
    tick >= SETTLE_UNTIL.get()
}

/// Build an LPT-first parallel claim permutation: heavy subtrees first, light subtrees second,
/// preserving relative order within each bucket. Every original index `0..count` appears exactly once.
fn build_lpt_order(count: usize, is_heavy: impl Fn(usize) -> bool, mut emit: impl FnMut(usize, u32)) {
    let mut k = 0usize;
    for i in 0..count {
        if is_heavy(i) {
            emit(k, i as u32);
            k += 1;
        }
    }
    for i in 0..count {
        if !is_heavy(i) {
            emit(k, i as u32);
            k += 1;
        }
    }
}

/// Populate the static `ORDER` claim table for a parallel pass of `count` jobs (heavy subtrees first).
fn prepare_parallel_order(count: u32) {
    build_lpt_order(count as usize, |i| JOBS.at(i).2, |slot, job| ORDER.set_at(slot, job));
}

/// Mode 1: X4's pass with the deferral, then the deferred subtrees on the job threads and here, joined. `serial`
/// (X4MP_BANK_PAR 2, row index 3): the same, no helper queued: the frame thread drains every job in the same order.
fn writer(bank: u32, now: f64, res: &Resolved, call: impl FnOnce() -> u64, serial: bool) -> u64 {
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
        REFUSED.fetch_add(1, Relaxed);
        return call();
    }
    PASSES.fetch_add(1, Relaxed);
    PASS.set((bank, now));
    COUNT.set(0);
    HEAVY_COUNT.set(0);
    ARENA_N.set(0);
    SNAPS_N.set(0);
    BUDGET_USED.set(0);
    BUDGET_HIT.set(false);
    zones::begin();
    COLLECT.set(true);
    let result = guard::finally(call, || COLLECT.set(false));
    flush_pass_counters();
    let count = COUNT.get();
    if count == 0 {
        return result;
    }
    let heavy = HEAVY_COUNT.get();
    let start = os::performance_counter() as u64;
    let max_h = HELPERS.min(crate::determinism::navigation::path_parallel::auto_max_helpers());
    let want_h = helpers_for_work(count, heavy, max_h, serial);
    // Determinism: disjoint subtrees queue frees/refcounts for canonical apply; k = 0 and k = max equal.
    let n_helpers = crate::perf::helpers::borrow_helpers(want_h);
    if n_helpers == 0 {
        // Fast serial path (tiny pass or serial mode): zero thread-pool, Work, pose_guard, or join overhead.
        OWNER.fetch_add(drain_serial(count, res), Relaxed);
    } else {
        CONTEXT.set([
            block.offset(thread_state::GAME_TIME).load_plain(),
            block.offset(thread_state::PREVIOUS_TIME).load_plain(),
            block.offset(thread_state::RNG_STATE).load_plain(),
            u64::from(block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>()),
        ]);
        let need_order = heavy != 0 && heavy < count;
        USE_ORDER.set(need_order);
        if need_order {
            prepare_parallel_order(count);
        }
        let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1).max(1);
        pose_guard::during(pose_guard::User::BankWriter, || {
            WORK.open(generation, count);
            guard::finally(
                || {
                    submit(generation, count, n_helpers);
                    OWNER.fetch_add(drain(res, false), Relaxed);
                },
                join,
            );
        });
    }
    zones::finish(res);
    walk::apply_queued();
    walk::free_queued(res);
    JOBS_TICKS.fetch_add((os::performance_counter() as u64).wrapping_sub(start), Relaxed);
    result
}

/// Work-weighted, topology-capped helper count for `count` jobs (`heavy` heavy subtrees, max `max_helpers`).
/// Skips thread-pool wakeup for tiny light-only passes (`< MIN_FORK_LIGHT`) and avoids 6C/6P oversubscription.
#[inline]
fn helpers_for_work(count: u32, heavy: u32, max_helpers: u32, serial: bool) -> u32 {
    if serial || max_helpers == 0 {
        return 0;
    }
    let min_fork = if heavy != 0 { MIN_FORK } else { MIN_FORK_LIGHT };
    if count < min_fork { 0 } else { (count / JOBS_PER_HELPER).clamp(1, max_helpers) }
}

/// Number of helper threads to queue for `count` deferred jobs (legacy helper preserved for unit tests).
#[cfg(test)]
#[inline]
fn helpers_for(count: u32, serial: bool) -> u32 {
    helpers_for_work(count, 1, HELPERS, serial)
}

/// Helpers are queued for a pass of `count` jobs (never in the serial mode).
#[cfg(test)]
fn forks(count: u32, serial: bool) -> bool {
    helpers_for(count, serial) > 0
}

/// Active thread-ID slots currently inside `bank_writer::drain()` (`Walk::build`).
/// Lets `anim_listeners` and `timed_sweep` recognize deferred `PropagateCacheFlags` work on both
/// `bw_owner` (frame thread) and `bw_worker` (`JobThread` helpers) even when X4's outer `BuildCache`
/// frame is not on the call stack.
const WALK_TID_SLOTS: usize = 32;
/// Active thread count inside `bank_writer::drain()` (0 fast-skips the 32-slot `WALK_TIDS` scan in `in_walk()`).
static WALK_ACTIVE: AtomicU32 = AtomicU32::new(0);
/// Thread IDs currently executing `Walk::build` (slot 0 reserved for frame-thread serial passes).
static WALK_TIDS: [AtomicU32; WALK_TID_SLOTS] = [const { AtomicU32::new(0) }; WALK_TID_SLOTS];

/// Return `true` if the calling thread is currently executing a `bank_writer` cache-build walk.
#[inline]
pub(crate) fn in_walk() -> bool {
    if WALK_ACTIVE.load(Acquire) == 0 {
        return false;
    }
    let tid = os::thread_id();
    if tid == 0 {
        return false;
    }
    WALK_TIDS.iter().any(|slot| slot.load(Acquire) == tid)
}

/// Claim a slot in `WALK_TIDS` for the calling thread while running `drain()`.
fn walk_tid_enter(tid: u32) -> Option<usize> {
    if tid == 0 {
        return None;
    }
    for (idx, slot) in WALK_TIDS.iter().enumerate() {
        if slot.compare_exchange(0, tid, Acquire, Relaxed).is_ok() {
            WALK_ACTIVE.fetch_add(1, Release);
            return Some(idx);
        }
    }
    None
}

/// Release a previously claimed `WALK_TIDS` slot on `drain()` exit.
fn walk_tid_leave(slot: Option<usize>) {
    if let Some(idx) = slot {
        WALK_TIDS[idx].store(0, Release);
        WALK_ACTIVE.fetch_sub(1, Release);
    }
}

/// Job `job_idx`: a deferred subtree, or a span of a zone's children (zones).
#[inline]
fn run(walk: &mut Walk, job_idx: u32) {
    let (component, s, _) = JOBS.at(job_idx as usize);
    walk.load(job_idx, s, SNAPS.at(s as usize), |k| ARENA_E.at(k));
    match zones::span(job_idx as usize) {
        0 => walk.build(component),
        children => zones::run(walk, component, children, job_idx, s),
    }
}

/// Drain every deferred job `0..count` directly on the frame thread in exact X4 order (no `Work` atomics).
fn drain_serial(count: u32, res: &Resolved) -> u64 {
    let (bank, now) = PASS.get();
    let tid_slot = walk_tid_enter(os::thread_id());
    guard::finally(
        || {
            let mut walk = Walk::for_pass(bank, now, res);
            for job_idx in 0..count {
                run(&mut walk, job_idx);
            }
            walk.flush_stats();
            zones::flush(&mut walk, false);
        },
        || walk_tid_leave(tid_slot),
    );
    u64::from(count)
}

/// Run claimed jobs until none is left (reuses one `Walk` state per thread, using guided batched claiming on
/// the light tail and skipping `ORDER` indirection when all jobs share the same weight class). `helps`: a helper's.
fn drain(res: &Resolved, helps: bool) -> u64 {
    let (bank, now) = PASS.get();
    let count = COUNT.get();
    let heavy = HEAVY_COUNT.get();
    let use_order = USE_ORDER.get();
    let mut done = 0u64;
    let tid_slot = walk_tid_enter(os::thread_id());
    guard::finally(
        || {
            let mut walk = Walk::for_pass(bank, now, res);
            while let Some((lo, hi)) = WORK.take_chunk(count, heavy) {
                for slot in lo..hi {
                    let job_idx = if use_order { ORDER.at(slot) } else { slot as u32 };
                    run(&mut walk, job_idx);
                }
                done += (hi - lo) as u64;
            }
            walk.flush_stats();
            zones::flush(&mut walk, helps);
        },
        || walk_tid_leave(tid_slot),
    );
    done
}

/// An X4 job thread's share: the frame thread's time and view for the batch, its own words put back after.
extern "C" fn helper(token: *mut c_void) {
    if !WORK.enter(token as usize as u32) {
        return;
    }
    guard::finally(
        || {
            let block = tls::x4_block();
            if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
                REFUSED.fetch_add(1, Relaxed);
                return;
            }
            let words = [
                thread_state::GAME_TIME,
                thread_state::PREVIOUS_TIME,
                thread_state::RNG_STATE,
                thread_state::VIEW_SELECTOR,
            ];
            let saved: [u64; 4] = [
                block.offset(words[0]).load_plain(),
                block.offset(words[1]).load_plain(),
                block.offset(words[2]).load_plain(),
                u64::from(block.offset(words[3]).load_plain::<u32>()),
            ];
            let put = |w: [u64; 4]| {
                block.offset(words[0]).store_plain(w[0]);
                block.offset(words[1]).store_plain(w[1]);
                block.offset(words[2]).store_plain(w[2]);
                block.offset(words[3]).store_plain(w[3] as u32);
            };
            let res = RESOLVED.get();
            put(CONTEXT.get());
            let k = zones::timed(|| guard::finally(|| drain(&res, true), || put(saved)));
            WORKER.fetch_add(k, Relaxed);
            USED.fetch_add(u64::from(k != 0), Relaxed);
        },
        || WORK.leave(),
    );
}

/// Queue up to `n_helpers` helper jobs on X4's job thread manager (the path pass's thunk and payload).
fn submit(generation: u32, count: u32, n_helpers: u32) {
    let manager = image::load_value::<usize>(&job_thread_manager::global::INSTANCE) as *mut c_void;
    if manager.is_null() {
        REFUSED.fetch_add(1, Relaxed);
        return;
    }
    let thunk = pathing_batch_job::proposed::function::RUN.entry().as_c().cast::<c_void>();
    let queue = job_thread_manager::proposed::function::QUEUE_JOB.as_c_fn::<Queue>();
    let mut payload = [0usize; job_thread_manager::proposed::PAYLOAD_BYTES as usize / size_of::<usize>()];
    payload[0] = generation as usize;
    payload[1] = helper as *const () as usize;
    let mut queued = 0u64;
    for _ in 0..n_helpers.min(count.saturating_sub(1)) {
        if WORK.next.0.load(Relaxed) >= count {
            break;
        }
        if queue(manager, thunk, payload.as_mut_ptr().cast(), 1, 0) < 0 {
            REFUSED.fetch_add(1, Relaxed);
            break;
        }
        queued += 1;
    }
    if queued != 0 {
        QUEUED.fetch_add(queued, Relaxed);
    }
}

/// Close the pass and wait for every admitted helper (brief pause spin before OS yield to avoid tail stalls).
fn join() {
    WORK.close();
    if WORK.joined() {
        return;
    }
    let tail = os::performance_counter() as u64;
    let limit = crate::perf::helpers::spin_limit(JOIN_SPINS);
    let mut spins = 0u32;
    while !WORK.joined() {
        if spins < limit {
            core::hint::spin_loop();
            spins += 1;
        } else {
            thread::switch_to_thread();
            spins = 0;
        }
    }
    let delta = (os::performance_counter() as u64).wrapping_sub(tail);
    JOIN_TICKS.fetch_add(delta, Relaxed);
    crate::perf::helpers::record_wait_bw(step_breakdown::qpc_to_ns(delta, step_breakdown::qpc_freq()));
}

/// Fields bw_* (the perf status row), once the switch was read.
pub(crate) fn fields(row: &mut Row<'_>) {
    if PAR.load(Relaxed) == UNREAD {
        return;
    }
    let freq = step_breakdown::qpc_freq();
    let par = PAR.load(Relaxed);
    row.u64("bw_par", if par == UNREAD { 0 } else { u64::from(par) });
    for (i, name) in ["bw_off", "bw_on", "bw_ver", "bw_ser"].into_iter().enumerate() {
        row.key_join(name, "_n").append_u64(PASS_N[i].load(Relaxed));
        row.key_join(name, "_ns").append_u64(step_breakdown::qpc_to_ns(PASS_TICKS[i].load(Relaxed), freq));
    }
    row.u64("bw_passes", PASSES.load(Relaxed));
    row.u64("bw_deferred", DEFERRED.load(Relaxed));
    row.u64("bw_gate_skips", GATE_SKIPS.load(Relaxed));
    row.u64("bw_in_place", IN_PLACE.load(Relaxed));
    row.u64("bw_snapshots", SNAPSHOTS.load(Relaxed));
    row.u64("bw_owner", OWNER.load(Relaxed));
    row.u64("bw_worker", WORKER.load(Relaxed));
    row.u64("bw_queued", QUEUED.load(Relaxed));
    row.u64("bw_used", USED.load(Relaxed));
    row.u64("bw_refused", REFUSED.load(Relaxed));
    row.u64("bw_site_refusals", SITE_REFUSALS.load(Relaxed));
    let u = UNMAPPED.load(Relaxed);
    if u != UNREAD && u != 0 {
        row.key("bw_status").append_text("refused:unmapped:").append_text(n::RVAS[u as usize - 1].0);
    }
    row.u64("bw_unmapped_refusals", UNMAPPED_REFUSALS.load(Relaxed));
    row.u64("bw_jobs_ns", step_breakdown::qpc_to_ns(JOBS_TICKS.load(Relaxed), freq));
    row.u64("bw_join_ns", step_breakdown::qpc_to_ns(JOIN_TICKS.load(Relaxed), freq));
    row.u64("bw_bodies", walk::BODIES.load(Relaxed));
    row.u64("bw_calls", walk::CALLS.load(Relaxed));
    row.u64("bw_limits", walk::LIMITS.load(Relaxed));
    row.u64("bw_leaked", walk::LEAKED.load(Relaxed));
    row.u64("bw_freed", walk::FREED.load(Relaxed));
    row.u64("bw_sub_lost", walk::SUB_LOST.load(Relaxed));
    row.u64("bw_load_skips", LOAD_SKIPS.load(Relaxed));
    row.u64("bw_handed_back", HANDED_BACK.load(Relaxed));
    row.u64("bw_handed_passes", HANDED_PASSES.load(Relaxed));
    row.u64("bw_pose_locked", walk::POSE_LOCKED.load(Relaxed));
    row.u64("bw_aligned", walk::ALIGNED.load(Relaxed));
    // The shared guard's numbers (every user's asks; pg_* tells the users apart).
    let (hooked, asks, wait_ns) = pose_guard::numbers();
    row.u64("bw_pose_hooked", u64::from(hooked));
    row.u64("bw_pose_asks", asks);
    row.u64("bw_pose_wait_ns", wait_ns);
    crate::perf::pose_guard::fields(row);
    speeds::fields(row);
    asks::fields(row);
}

/// Cache-line-aligned `AtomicU64` preventing false sharing between `Work.live` and `Work.next`.
#[repr(align(64))]
struct AlignedU64(AtomicU64);

/// Cache-line-aligned `AtomicU32` preventing false sharing between `Work.next` and `Work.live`.
#[repr(align(64))]
struct AlignedU32(AtomicU32);

/// The upper half identifies the open generation, the lower half counts admitted helpers (as movement/sector).
/// `live` and `next` sit on separate 64-byte cache lines to eliminate cross-core false sharing during claims.
struct Work {
    /// Open generation (upper 32 bits) and admitted helpers (lower 32 bits).
    live: AlignedU64,
    /// The next walk index a helper takes.
    next: AlignedU32,
}

impl Work {
    /// Initially closed.
    const fn new() -> Self {
        Self { live: AlignedU64(AtomicU64::new(0)), next: AlignedU32(AtomicU32::new(0)) }
    }

    /// Publish a pass's jobs.
    fn open(&self, generation: u32, _count: u32) {
        self.next.0.store(0, Relaxed);
        self.live.0.store(u64::from(generation) << 32, Release);
    }

    /// A helper of an old pass reads nothing.
    fn enter(&self, generation: u32) -> bool {
        let mut word = self.live.0.load(Acquire);
        while generation != 0 && word >> 32 == u64::from(generation) {
            match self.live.0.compare_exchange_weak(word, word + 1, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(next) => word = next,
            }
        }
        false
    }

    /// Claim one job (single-item API preserved for serial-order tests).
    #[cfg(test)]
    fn take(&self, count: u32) -> Option<usize> {
        let index = self.next.0.fetch_add(1, Relaxed);
        (index < count).then_some(index as usize)
    }

    /// Claim a guided batch `[lo, hi)` of jobs: 1 at a time in the heavy prefix `[0, heavy_count)` for
    /// straggler-free LPT balance, then up to `LIGHT_CHUNK_MAX` light jobs per atomic in `[heavy_count, count)`.
    #[inline]
    fn take_chunk(&self, count: u32, heavy_count: u32) -> Option<(usize, usize)> {
        let peek = self.next.0.load(Relaxed);
        if peek >= count {
            return None;
        }
        let want = if peek < heavy_count { 1 } else { ((count - peek) / 32).clamp(1, LIGHT_CHUNK_MAX) };
        let lo = self.next.0.fetch_add(want, Relaxed);
        if lo >= count {
            return None;
        }
        let hi = lo.saturating_add(want).min(count);
        Some((lo as usize, hi as usize))
    }

    /// A helper leaves.
    fn leave(&self) {
        self.live.0.fetch_sub(1, Release);
    }

    /// No new helper is admitted.
    fn close(&self) {
        self.live.0.fetch_and(u64::from(u32::MAX), AcqRel);
    }

    /// Every admitted helper left.
    fn joined(&self) -> bool {
        self.live.0.load(Acquire) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is 1 (the writer on by default); '0' is off; 1 and 2 are taken; any other text is off.
    #[test]
    fn unset_is_on_zero_is_off() {
        assert_eq!(mode_of(0, 0, 2, 1), 1);
        assert_eq!(mode_of(1, b'0', 2, 1), 0);
        assert_eq!(mode_of(1, b'1', 2, 1), 1);
        assert_eq!(mode_of(1, b'2', 2, 1), 2);
        assert_eq!(mode_of(1, b'3', 2, 1), 0);
        assert_eq!(mode_of(1, b'x', 2, 1), 0);
        assert_eq!(mode_of(2, b'1', 2, 1), 0);
    }

    /// A made-up build table that lacks one of the writer's RVAs (SPEC_STACK, as 634655's lacked it): that one is
    /// named and the writer does not arm; a table holding every one (or 9.00 itself) arms.
    #[test]
    fn an_unmapped_rva_refuses_the_writer() {
        let table = |rva: u32| rva != n::SPEC_STACK && n::RVAS.iter().any(|&(_, r)| r == rva);
        let u = first_unmapped(&n::RVAS, table);
        assert_ne!(u, 0);
        assert_eq!(n::RVAS[u as usize - 1].0, "SPEC_STACK");
        assert_eq!(first_unmapped(&n::RVAS, |_| true), 0);
        assert_eq!(first_unmapped(&n::RVAS, |_| false), 1);
        assert!(n::RVAS.iter().any(|&(name, rva)| name == "TRUNC_STACK" && rva == n::TRUNC_STACK));
    }

    /// A load (not live), the first SETTLE_TICKS ticks after it, and every later load (a Resync, a join) leave the
    /// pass to X4; a live, settled world gives it to the writer.
    #[test]
    fn loads_and_their_first_ticks_stay_x4s() {
        // The save is loading: X4's pass, however many ticks.
        assert!(!settled(false, 0));
        assert!(!settled(false, 1));
        // Live at tick 1 (bkL's first pass after the load): the settle ticks are X4's.
        assert!(!settled(true, 1));
        assert!(!settled(true, 2));
        assert!(settled(true, 1 + SETTLE_TICKS));
        assert!(settled(true, 50));
        // A Resync: loading again, then live: the settle starts over from that tick.
        assert!(!settled(false, 3000));
        assert!(!settled(true, 3001));
        assert!(settled(true, 3001 + SETTLE_TICKS));
    }

    /// Value 1 forks from MIN_FORK jobs and scales helpers cleanly; value 2 never does.
    #[test]
    fn serial_queues_no_helper() {
        // X4MP_BANK_PAR 1 forks from MIN_FORK jobs on; 2 never does, at any size.
        assert!(forks(MIN_FORK, false));
        assert!(!forks(MIN_FORK - 1, false));
        assert!(!forks(MIN_FORK, true));
        assert!(!forks(CAP as u32, true));
        // Adaptive helper scaling: small parallel batches don't wake all 7 helpers; full galaxy passes do.
        assert_eq!(helpers_for(0, false), 0);
        assert_eq!(helpers_for(MIN_FORK - 1, false), 0);
        assert_eq!(helpers_for(MIN_FORK, false), 1);
        assert_eq!(helpers_for(32, false), 2);
        assert_eq!(helpers_for(48, false), 3);
        assert_eq!(helpers_for(112, false), HELPERS);
        assert_eq!(helpers_for(350, false), HELPERS);
        // Work-weighted + topology-capped helper scaling: tiny light-only passes stay serial; 6C/6P caps at 5.
        assert_eq!(helpers_for_work(24, 0, 7, false), 0);
        assert_eq!(helpers_for_work(32, 0, 7, false), 2);
        assert_eq!(helpers_for_work(16, 1, 7, false), 1);
        assert_eq!(helpers_for_work(350, 10, 5, false), 5);
        assert_eq!(helpers_for_work(350, 10, 7, false), 7);
    }

    /// LPT ordering puts heavy subtrees first while preserving every job index exactly once for deterministic frees.
    #[test]
    fn lpt_order_schedules_heavy_subtrees_first_as_bijection() {
        let heavy = [false, true, false, false, true, false, true, false];
        let mut order = [0u32; 8];
        build_lpt_order(heavy.len(), |i| heavy[i], |slot, job| order[slot] = job);
        assert_eq!(order, [1, 4, 6, 0, 2, 3, 5, 7]);
    }

    /// Value 2's frame thread alone drains every job once, in value 1's claim order.
    #[test]
    fn serial_drains_every_job_in_order() {
        // Value 2's frame thread alone claims jobs 0..count, each once, in the order value 1's claims hand them out:
        // the same deferred subtrees and the same Walk::build calls, so the same bank bytes; only the writing thread
        // differs.
        let work = Work::new();
        work.open(5, 20);
        let mut n = 0;
        while let Some(i) = work.take(20) {
            assert_eq!(i, n);
            n += 1;
        }
        assert_eq!(n, 20);
        assert!(work.take(20).is_none());
        work.close();
        assert!(work.joined());
        // A helper of the pass that arrives after the close is not admitted.
        assert!(!work.enter(5));
    }

    /// Microbenchmark 8-thread `Work` claiming on 1,024 deferred jobs (64 heavy + 960 light).
    #[test]
    fn ws_b_bench_bank_writer_work_8t() {
        extern crate std;
        use std::sync::{Arc, Barrier};
        use std::thread;
        use std::vec::Vec;
        use x4::os;

        let work = Arc::new(Work::new());
        let start_bar = Arc::new(Barrier::new(8));
        let end_bar = Arc::new(Barrier::new(8));
        let count = 1024u32;
        let heavy = 64u32;
        let passes = 400u32;
        let mut handles = Vec::with_capacity(7);
        for _ in 0..7 {
            let w = Arc::clone(&work);
            let sb = Arc::clone(&start_bar);
            let eb = Arc::clone(&end_bar);
            handles.push(thread::spawn(move || {
                let mut total = 0u64;
                for pass in 1..=passes {
                    sb.wait();
                    if w.enter(pass) {
                        while let Some((lo, hi)) = w.take_chunk(count, heavy) {
                            for idx in lo..hi {
                                total = total.wrapping_add(idx as u64);
                            }
                        }
                        w.leave();
                    }
                    eb.wait();
                }
                total
            }));
        }

        let freq = os::performance_frequency() as f64;
        let mut owner_total = 0u64;
        let t0 = os::performance_counter();
        for pass in 1..=passes {
            work.open(pass, count);
            start_bar.wait();
            while let Some((lo, hi)) = work.take_chunk(count, heavy) {
                for idx in lo..hi {
                    owner_total = owner_total.wrapping_add(idx as u64);
                }
            }
            work.close();
            while !work.joined() {
                core::hint::spin_loop();
            }
            end_bar.wait();
        }
        let t1 = os::performance_counter();
        for h in handles {
            owner_total = owner_total.wrapping_add(h.join().unwrap());
        }
        let expected_sum = (passes as u64) * (count as u64 * (count as u64 - 1) / 2);
        assert_eq!(owner_total, expected_sum);
        let ns = ((t1 - t0) as f64 * 1e9 / freq) / passes as f64;
        std::println!("WS_B_BENCH bank_writer_work_8t (1024 jobs): {:.0}ns/pass", ns);
    }
}
