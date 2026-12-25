//! The wall itself (mode 2): a UI move on a helper while the main thread goes on. A question with an answer ahead is
//! answered from it, a function that reaches nothing of the world runs at once, and every other one waits until the
//! main thread lends the world: it stands still inside `lend` until the UI move is done. A function nobody
//! classified costs time, never a race.
//!
//! The caller owns the hand-over and the join: `publish()` on the main thread before the job starts, `job(..)` around
//! the UI move on the helper, `lend(..)` on the main thread around its wait for the finished job.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
};

use x4::thread::{self, Handle, WAIT_FOREVER};
use x4::wall::{Call, STACK_ARGS, run};
use x4::{Address, Global, guard, os};

/// The helper inside a job, 0 none.
static HELPER: AtomicU32 = AtomicU32::new(0);
/// The main thread stands still inside `lend`.
static LENT: AtomicBool = AtomicBool::new(false);
/// Set while the world is lent (manual reset).
static OPEN: Global<Option<Handle>> = Global::new(None);

/// Jobs run.
pub(super) static JOBS: AtomicU64 = AtomicU64::new(0);
/// Time of the jobs.
pub(super) static JOB_NS: AtomicU64 = AtomicU64::new(0);
/// Jobs that needed the world.
pub(super) static NEEDS: AtomicU64 = AtomicU64::new(0);
/// Time they waited for it.
pub(super) static NEED_NS: AtomicU64 = AtomicU64::new(0);

/// Before the first job: the event helpers wait on.
pub(super) fn prepare() -> bool {
    if OPEN.get().is_none() {
        OPEN.set(thread::event_create(true, false));
    }
    OPEN.get().is_some()
}

/// The current thread runs a job.
pub(crate) fn on_helper() -> bool {
    let helper = HELPER.load(Relaxed);
    helper != 0 && helper == os::thread_id()
}

/// A job runs now.
pub(super) fn busy() -> bool {
    HELPER.load(SeqCst) != 0
}

/// Helpers inside `reader`.
static READERS: AtomicU32 = AtomicU32::new(0);

/// Any helper: work that reads components of the world through their own memory while the simulation runs. X4 frees
/// dead components at one point of its step; the main thread waits there until nobody is inside. The work must not
/// wait for the main thread.
#[allow(dead_code, reason = "the background checks' station calls it once it runs beside the simulation")]
pub(crate) fn reader(work: impl FnOnce()) {
    READERS.fetch_add(1, SeqCst);
    guard::finally(work, || {
        READERS.fetch_sub(1, SeqCst);
    });
}

/// Main thread: nobody is inside `reader` any more; the time waited.
pub(super) fn readers_out() -> u64 {
    if READERS.load(SeqCst) == 0 {
        return 0;
    }
    let from = os::now_ns();
    while READERS.load(SeqCst) != 0 {
        core::hint::spin_loop();
    }
    os::now_ns() - from
}

/// Calls one job leaves for later at most.
const LATER: usize = 32;
/// The calls left and their functions, in order. The helper's while it runs, the main thread's after the job.
static LEFT: Global<[(Call, Address); LATER]> = Global::new([(NO_CALL, Address::NULL); LATER]);
/// Their number.
static LEFT_N: Global<usize> = Global::new(0);
/// No call.
const NO_CALL: Call = Call { ints: [0; 4], floats: [[0; 2]; 4], rax: 0, number: 0, xmm0: [0; 2] };
/// Calls left for later and made.
pub(super) static SETTLED: AtomicU64 = AtomicU64::new(0);

/// Helper, the world not lent: leave `call` (four register arguments at most, no pointer among them, no answer) for
/// `settle`; false elsewhere and when there is no room.
pub(super) fn later(call: &mut Call, target: Address) -> bool {
    let n = LEFT_N.get();
    if n == LATER || !on_helper() || lent() {
        return false;
    }
    LEFT.with_mut(|left| left[n] = (*call, target));
    LEFT_N.set(n + 1);
    call.rax = 0;
    true
}

/// The world stands still: make the calls left, in order.
fn settle() {
    let n = LEFT_N.get();
    if n == 0 {
        return;
    }
    LEFT_N.set(0);
    for (mut call, target) in LEFT.get().into_iter().take(n) {
        run(&mut call, target, &[0; STACK_ARGS]);
        SETTLED.fetch_add(1, Relaxed);
    }
}

/// The world is lent to the job.
pub(super) fn lent() -> bool {
    LENT.load(Acquire)
}

/// Helper: run one UI move behind the wall.
pub(crate) fn job(run: impl FnOnce()) {
    let from = os::now_ns();
    HELPER.store(os::thread_id(), SeqCst);
    JOBS.fetch_add(1, Relaxed);
    guard::finally(run, || HELPER.store(0, SeqCst));
    JOB_NS.fetch_add(os::now_ns() - from, Relaxed);
}

/// Main thread, where it waits for the finished job: `wait` runs with the world lent.
pub(crate) fn lend(wait: impl FnOnce()) {
    let Some(open) = OPEN.get() else { return wait() };
    LENT.store(true, Release);
    open.set();
    guard::finally(wait, || {
        LENT.store(false, Release);
        open.reset();
    });
    settle();
}

/// Helper inside a job: return only when the world is lent (until the job ends). Elsewhere: at once.
pub(crate) fn need() {
    if !on_helper() || lent() {
        return;
    }
    let from = os::now_ns();
    if let Some(open) = OPEN.get() {
        while !lent() {
            open.wait(WAIT_FOREVER);
        }
    }
    settle();
    NEEDS.fetch_add(1, Relaxed);
    NEED_NS.fetch_add(os::now_ns() - from, Relaxed);
}
