//! OWN SUBSYSTEMS, step 2 (main's GO 15 Dec 13:23): the PARALLEL BANK WRITER. X4 publishes every component's motion
//! into its view-cache banks with one serial walk a step (U::Component::BuildCache from the frame update, 2.0-2.5 ms a
//! step at 155 ships, rd338f). Prototype: X4 walks the top of the tree (galaxy, clusters, sectors, zones) as before;
//! every BuildCache call at DEFER_DEPTH (the objects of a zone) is not run in place but recorded with a snapshot of
//! X4's specification stacks (walk.rs); after X4's pass returns, the recorded subtrees are built by our Rust walk on
//! X4's job threads and the frame thread, then joined before anything reads the bank (the swap comes later in slot 3).
//! Subtrees are disjoint (one writer per component); the ancestors' count-downs of removed one-shot entries are
//! applied on the frame thread after the join.
//! Switch X4MP_BANK_PAR (environment; this line has no phase plan): 0 off | 1 parallel writer (the default:
//! unset is 1) | 2 the same walk (the same deferral, order and writes) with no helper: every job on the frame thread.
//! Fields bw_* in the perf status row. Refused (X4's pass runs as is) when BuildCache's PropagateCacheFlags sites do not hold X4's direct call.
//! Release-line port of the bg line's writer (own-13): the verifier (X4MP_BANK_VERIFY, it needs the bg line's
//! own-motion site stubs) and the helper placement (X4MP_POOL_SPARE_SIBLING) stay on the bg line. An emptied
//! specification list is freed by the frame thread after the join, in X4's order (bw_freed; bw_leaked when not).
//! Leak-free by construction: a pass is X4's own while the world is not live and for SETTLE_TICKS after (a load,
//! Resync or join: bw_load_skips), and a subtree is deferred only while the specifications below the pass's deferred
//! subtrees fit the after-join queues (walk::admit; the others run X4's body in place: bw_handed_back).
mod walk;
mod x4_needs;

use core::ffi::c_void;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{job_thread_manager, pathing_batch_job, thread_state};
use x4::{Cell, Row, guard, image, os, thread, tls};

use crate::perf::pose_guard;

use walk::{SNAP_MAX, SnapEntry, Walk};
use x4_needs as n;

/// Depth of the deferred calls below the pass root (galaxy 0, cluster 1, sector 2, zone 3, object 4).
const DEFER_DEPTH: i64 = 4;
/// Deferred calls a pass can hold (more run in place).
const CAP: usize = 16384;
/// Snapshot entries a pass can hold.
const ARENA: usize = 1 << 16;
/// Snapshots a pass can hold.
const HEADS: usize = 8192;
/// Fewer jobs than this run on the frame thread alone.
const MIN_FORK: u32 = 8;
/// X4 job threads asked to help (the frame thread drains too).
const HELPERS: u32 = 7;
/// Gate ticks after the world turns live (a load, a Resync, a join) whose passes stay X4's own: the first pass
/// after a save load empties the load's one-shot lists (about 421,000 at bkL) all at once.
const SETTLE_TICKS: u64 = 2;

/// Same queue and thunk ABI as the path pass. QueueJob copies its payload.
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

/// Unread marker of the switches.
const UNREAD: u32 = u32::MAX;
/// X4MP_BANK_PAR.
static PAR: AtomicU32 = AtomicU32::new(UNREAD);
/// Set while X4's outer pass runs in mode 1: calls at DEFER_DEPTH are recorded.
static COLLECT: AtomicBool = AtomicBool::new(false);

/// The deferred calls (component, snapshot index).
static JOBS: Cell<[(usize, u32); CAP]> = Cell::new([(0, 0); CAP]);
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
/// Time the frame thread waited for helpers after closing a pass, ns.
static JOIN_NS: AtomicU64 = AtomicU64::new(0);
/// Time from the end of X4's pass to the end of the join, ns.
static JOBS_NS: AtomicU64 = AtomicU64::new(0);
/// Outer pass clocks by mode (off, writer, unused (the bg line's verify), serial writer): passes and ns.
static PASS_N: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The same passes' time by mode, ns.
static PASS_NS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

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
fn par() -> u32 {
    read(&PAR, crate::perf::switches::BANK_PAR, 2, 1)
}

/// The first of `needs` that `mapped` does not hold, as its index + 1; 0 when every one is mapped.
fn first_unmapped(needs: &[(&str, u32)], mapped: impl Fn(u32) -> bool) -> u32 {
    needs.iter().position(|&(_, rva)| !mapped(rva)).map_or(0, |k| k as u32 + 1)
}

/// The running build's table maps every RVA of the writer (else it never arms; bw_status names the first missing).
fn rvas_mapped() -> bool {
    let mut u = UNMAPPED.load(Acquire);
    if u == UNREAD {
        u = first_unmapped(&n::RVAS, image::mapped);
        UNMAPPED.store(u, Release);
    }
    u == 0
}

/// BuildCache's PropagateCacheFlags sites hold X4's direct call (nothing routes them).
fn sites_plain() -> bool {
    let target = image::address(n::PROPAGATE_CACHE_FLAGS).value();
    n::PCF_SITES.iter().all(|&rva| {
        let at = image::address(rva);
        at.read::<u8>() == Some(0xe8)
            && at
                .offset(1)
                .read::<i32>()
                .is_some_and(|rel| (at.value() as i64 + 5 + i64::from(rel)) as usize == target)
    })
}

/// From the scope wrapper's BuildCache entry on the frame thread, before X4's body: true when the call was taken
/// (deferred, or X4's gate is shut so its body would do nothing) and X4's body must not run.
pub(crate) fn defer(component: usize, depth: i64) -> bool {
    if depth != DEFER_DEPTH || !COLLECT.load(Relaxed) {
        return false;
    }
    if !walk::gate_open(component) {
        GATE_SKIPS.fetch_add(1, Relaxed);
        return true;
    }
    let n = COUNT.get();
    if n as usize >= CAP {
        IN_PLACE.fetch_add(1, Relaxed);
        return false;
    }
    // The queues after the join hold every removal of the deferred subtrees by construction: a subtree whose
    // specifications would not fit runs X4's own body here (X4 frees its lists and counts its ancestors down at once).
    let below = walk::specs_below(component);
    let Some(used) = walk::admit(BUDGET_USED.get(), below, walk::CAPACITY as u64) else {
        HANDED_BACK.fetch_add(1, Relaxed);
        if !BUDGET_HIT.get() {
            BUDGET_HIT.set(true);
            HANDED_PASSES.fetch_add(1, Relaxed);
        }
        return false;
    };
    let key = walk::stack_key();
    let mut index = SNAPS_N.get();
    if index == 0 || LAST_KEY.get() != key {
        let mut snap = [SnapEntry::EMPTY; SNAP_MAX];
        let start = ARENA_N.get();
        let Some((k, total, tcount)) = walk::from_globals(PASS.get().1, &mut snap) else {
            IN_PLACE.fetch_add(1, Relaxed);
            return false;
        };
        if index >= HEADS || start + k > ARENA {
            IN_PLACE.fetch_add(1, Relaxed);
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
        SNAPSHOTS.fetch_add(1, Relaxed);
    }
    JOBS.set_at(n as usize, (component, (index - 1) as u32));
    COUNT.set(n + 1);
    BUDGET_USED.set(used);
    DEFERRED.fetch_add(1, Relaxed);
    true
}

/// From the scope wrapper around an outermost BuildCache pass on the frame thread: X4's pass (`call`), with the
/// writer around it when its switch is on.
pub(crate) fn outer(bank: u64, now: f64, call: impl FnOnce() -> u64) -> u64 {
    let p = par();
    if p == 0 {
        return call();
    }
    if !rvas_mapped() {
        UNMAPPED_REFUSALS.fetch_add(1, Relaxed);
        return call();
    }
    if !settled(x4::gate::active() && !x4::gate::loading(), x4::gate::tick()) {
        LOAD_SKIPS.fetch_add(1, Relaxed);
        return call();
    }
    let start = os::now_ns();
    let mode = if p != 0 && sites_plain() {
        if p == 2 { 3 } else { 1 }
    } else {
        if p != 0 {
            SITE_REFUSALS.fetch_add(1, Relaxed);
        }
        0
    };
    let result = match mode {
        1 => writer(bank as u32, now, call, false),
        3 => writer(bank as u32, now, call, true),
        _ => call(),
    };
    PASS_N[mode].fetch_add(1, Relaxed);
    PASS_NS[mode].fetch_add(os::now_ns().saturating_sub(start), Relaxed);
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

/// Mode 1: X4's pass with the deferral, then the deferred subtrees on the job threads and here, joined. `serial`
/// (X4MP_BANK_PAR 2, row index 3): the same, no helper queued: the frame thread drains every job in the same order.
fn writer(bank: u32, now: f64, call: impl FnOnce() -> u64, serial: bool) -> u64 {
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
        REFUSED.fetch_add(1, Relaxed);
        return call();
    }
    PASSES.fetch_add(1, Relaxed);
    PASS.set((bank, now));
    COUNT.set(0);
    ARENA_N.set(0);
    SNAPS_N.set(0);
    BUDGET_USED.set(0);
    BUDGET_HIT.set(false);
    COLLECT.store(true, Release);
    let result = guard::finally(call, || COLLECT.store(false, Release));
    let count = COUNT.get();
    if count == 0 {
        return result;
    }
    let start = os::now_ns();
    CONTEXT.set([
        block.offset(thread_state::GAME_TIME).load_plain(),
        block.offset(thread_state::PREVIOUS_TIME).load_plain(),
        block.offset(thread_state::RNG_STATE).load_plain(),
        u64::from(block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>()),
    ]);
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1).max(1);
    let fork = forks(count, serial);
    pose_guard::during(pose_guard::User::BankWriter, || {
        WORK.open(generation, count);
        guard::finally(
            || {
                if fork {
                    submit(generation, count);
                }
                OWNER.fetch_add(drain(), Relaxed);
            },
            join,
        );
    });
    walk::apply_queued();
    walk::free_queued();
    JOBS_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    result
}

/// Helpers are queued for a pass of `count` jobs (never in the serial mode).
fn forks(count: u32, serial: bool) -> bool {
    !serial && count >= MIN_FORK
}

/// Active thread-ID slots currently inside `bank_writer::drain()` (`Walk::build`).
/// Lets `anim_listeners` and `timed_sweep` recognize deferred `PropagateCacheFlags` work on both
/// `bw_owner` (frame thread) and `bw_worker` (`JobThread` helpers) even when X4's outer `BuildCache`
/// frame is not on the call stack.
const WALK_TID_SLOTS: usize = 32;
static WALK_TIDS: [AtomicU32; WALK_TID_SLOTS] = [const { AtomicU32::new(0) }; WALK_TID_SLOTS];

/// Return `true` if the calling thread is currently executing a `bank_writer` cache-build walk.
pub(crate) fn in_walk() -> bool {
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
            return Some(idx);
        }
    }
    None
}

/// Release a previously claimed `WALK_TIDS` slot on `drain()` exit.
fn walk_tid_leave(slot: Option<usize>) {
    if let Some(idx) = slot {
        WALK_TIDS[idx].store(0, Release);
    }
}

/// Run claimed jobs until none is left.
fn drain() -> u64 {
    let (bank, now) = PASS.get();
    let count = COUNT.get();
    let mut done = 0;
    let tid_slot = walk_tid_enter(os::thread_id());
    guard::finally(
        || {
            while let Some(i) = WORK.take(count) {
                let (component, s) = JOBS.at(i);
                let (start, len, total, tcount) = SNAPS.at(s as usize);
                let mut snap = [SnapEntry::EMPTY; SNAP_MAX];
                for (j, e) in snap.iter_mut().enumerate().take(len as usize) {
                    *e = ARENA_E.at(start as usize + j);
                }
                Walk::new(bank, now, &snap[..len as usize], total, tcount, i as u32).build(component);
                done += 1;
            }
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
            put(CONTEXT.get());
            let k = guard::finally(drain, || put(saved));
            WORKER.fetch_add(k, Relaxed);
            USED.fetch_add(u64::from(k != 0), Relaxed);
        },
        || WORK.leave(),
    );
}

/// Queue helper jobs on X4's job thread manager (the path pass's thunk and payload).
fn submit(generation: u32, count: u32) {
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
    for _ in 0..HELPERS.min(count.saturating_sub(1)) {
        if WORK.next.load(Relaxed) >= count {
            break;
        }
        if queue(manager, thunk, payload.as_mut_ptr().cast(), 1, 0) < 0 {
            REFUSED.fetch_add(1, Relaxed);
            break;
        }
        QUEUED.fetch_add(1, Relaxed);
    }
}

/// Close the pass and wait for every admitted helper.
fn join() {
    WORK.close();
    let tail = os::now_ns();
    while !WORK.joined() {
        thread::switch_to_thread();
    }
    JOIN_NS.fetch_add(os::now_ns().saturating_sub(tail), Relaxed);
}

/// Fields bw_* (the perf status row), once the switch was read.
pub(crate) fn fields(row: &mut Row<'_>) {
    if PAR.load(Relaxed) == UNREAD {
        return;
    }
    let par = PAR.load(Relaxed);
    row.u64("bw_par", if par == UNREAD { 0 } else { u64::from(par) });
    for (i, name) in ["bw_off", "bw_on", "bw_ver", "bw_ser"].into_iter().enumerate() {
        row.key_join(name, "_n").append_u64(PASS_N[i].load(Relaxed));
        row.key_join(name, "_ns").append_u64(PASS_NS[i].load(Relaxed));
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
    row.u64("bw_jobs_ns", JOBS_NS.load(Relaxed));
    row.u64("bw_join_ns", JOIN_NS.load(Relaxed));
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
    // The shared guard's numbers (every user's asks; pg_* tells the users apart).
    let (hooked, asks, wait_ns) = pose_guard::numbers();
    row.u64("bw_pose_hooked", u64::from(hooked));
    row.u64("bw_pose_asks", asks);
    row.u64("bw_pose_wait_ns", wait_ns);
    crate::perf::pose_guard::fields(row);
}

/// The upper half identifies the open generation, the lower half counts admitted helpers (as movement/sector).
struct Work {
    /// Open generation (upper 32 bits) and admitted helpers (lower 32 bits).
    live: AtomicU64,
    /// The next walk index a helper takes.
    next: AtomicU32,
}

impl Work {
    /// Initially closed.
    const fn new() -> Self {
        Self { live: AtomicU64::new(0), next: AtomicU32::new(0) }
    }

    /// Publish a pass's jobs.
    fn open(&self, generation: u32, _count: u32) {
        self.next.store(0, Relaxed);
        self.live.store(u64::from(generation) << 32, Release);
    }

    /// A helper of an old pass reads nothing.
    fn enter(&self, generation: u32) -> bool {
        let mut word = self.live.load(Acquire);
        while generation != 0 && word >> 32 == u64::from(generation) {
            match self.live.compare_exchange_weak(word, word + 1, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(next) => word = next,
            }
        }
        false
    }

    /// Claim one job.
    fn take(&self, count: u32) -> Option<usize> {
        let index = self.next.fetch_add(1, Relaxed);
        (index < count).then_some(index as usize)
    }

    /// A helper leaves.
    fn leave(&self) {
        self.live.fetch_sub(1, Release);
    }

    /// No new helper is admitted.
    fn close(&self) {
        self.live.fetch_and(u64::from(u32::MAX), AcqRel);
    }

    /// Every admitted helper left.
    fn joined(&self) -> bool {
        self.live.load(Acquire) == 0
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

    /// Value 1 forks from MIN_FORK jobs; value 2 never does.
    #[test]
    fn serial_queues_no_helper() {
        // X4MP_BANK_PAR 1 forks from MIN_FORK jobs on; 2 never does, at any size.
        assert!(forks(MIN_FORK, false));
        assert!(!forks(MIN_FORK - 1, false));
        assert!(!forks(MIN_FORK, true));
        assert!(!forks(CAP as u32, true));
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
}
