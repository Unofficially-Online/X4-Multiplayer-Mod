//! One wake for one job (`X4MP_JOB_WAKE`: unset, on under Wine and Proton alone; `0` off; `1` on Windows too).
//!
//! X4's job threads sleep at one semaphore, and a queued job releases it once. Windows wakes one thread for that. Wine
//! may wake every thread that sleeps there: 30 on a big processor, of which 29 go back to sleep. Measured under Proton
//! on a server processor: 390 releases a step meant for a dozen threads. Here the semaphore is a number of ours and a
//! sleep on its address, where a wake gets one thread on either system (`count`). The queue, its lock and its order
//! stay X4's, and so does all that a job does; which thread takes a job, and when, was never part of a result.
//!
//! X4 also sets a job thread's priority at the start of every job, nearly always the one it has. Under Wine each time
//! is a question to its server; the same priority is not set twice.
//!
//! A thread that slept before our calls were in (`sites`) would come back into X4's code with a wake that is no job. So
//! X4's semaphore goes on until every job thread has come through `wait` once.
mod count;
mod sites;

use core::ffi::{CStr, c_void};
use core::sync::atomic::{
    AtomicI32, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::job_thread_manager::global::INSTANCE;
use x4::data::job_thread_manager::proposed::WORKERS;
use x4::hook::Code;
use x4::thread::{Handle, WAIT_FAILED};
use x4::{Address, Cell, Row, image, os};

use super::{ab, switches};
use count::{Count, Sleep};

/// The switch.
const KEY: &CStr = c"X4MP_JOB_WAKE";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The first step with it: X4's threads are long there.
const FIRST_TICK: u64 = 30;
/// The semaphore's place in X4's JobThreadManager.
const SEMAPHORE: usize = 0x530;
/// Room for job threads; X4 makes 32 at most.
const ROOM: usize = 64;
/// A priority no thread has.
const UNKNOWN: i32 = i32::MIN;

/// Not looked at yet.
const UNTRIED: u32 = 0;
/// X4's calls are ours.
const IN: u32 = 1;
/// X4's code or this system is not as read: X4's calls stay.
const REFUSED: u32 = 2;

/// WaitForSingleObject.
type Wait = extern "C" fn(*mut c_void, u32) -> u32;
/// ReleaseSemaphore.
type ReleaseJobs = extern "C" fn(*mut c_void, i32, *mut i32) -> i32;
/// SetThreadPriority.
type SetPriority = extern "C" fn(*mut c_void, i32) -> i32;

/// 1 wanted, 0 not.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// `UNTRIED`, `IN` or `REFUSED`.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// Set before X4's calls are ours, never taken back.
static SLEEP: Cell<Option<Sleep>> = Cell::new(None);
/// The jobs.
static COUNT: Count = Count::new();
/// X4's job threads.
static THREADS: AtomicU32 = AtomicU32::new(0);
/// Of them, those that came through `wait` since the calls are ours.
static CAME: AtomicU32 = AtomicU32::new(0);
/// The job threads we know.
static KNOWN: [Worker; ROOM] = [const { Worker::new() }; ROOM];
/// Changes of the way, and their time on the frame thread in nanoseconds.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// See `TURNS`.
static TURNS_NS: AtomicU64 = AtomicU64::new(0);
/// Priorities set.
static SET: AtomicU64 = AtomicU64::new(0);
/// Priorities the thread had already.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// A job thread; written by itself.
struct Worker {
    /// Its id, 0: nobody's place.
    thread: AtomicU32,
    /// 1: it came through `wait`.
    came: AtomicU32,
    /// The priority X4 gave it last.
    priority: AtomicI32,
}

impl Worker {
    /// Nobody's.
    const fn new() -> Self {
        Self { thread: AtomicU32::new(0), came: AtomicU32::new(0), priority: AtomicI32::new(UNKNOWN) }
    }

    /// Nobody's again.
    fn forget(&self) {
        self.priority.store(UNKNOWN, Relaxed);
        self.came.store(0, Relaxed);
        self.thread.store(0, Release);
    }
}

/// The place of thread `id` in `known`, its first time a new one; None: all are taken.
fn place(known: &[Worker; ROOM], id: u32) -> Option<&Worker> {
    let first = (id >> 2) as usize; // a thread's id is a multiple of four
    (0..ROOM).map(|i| &known[(first + i) % ROOM]).find(|worker| {
        let there = worker.thread.load(Acquire);
        there == id || there == 0 && worker.thread.compare_exchange(0, id, Acquire, Acquire).is_ok()
    })
}

/// `0` off, `1` on, anything else (nothing, as a rule): on under Wine.
fn wanted(text: &[u8], wine: impl FnOnce() -> bool) -> bool {
    match text {
        b"0" => false,
        b"1" => true,
        _ => wine(),
    }
}

/// The switch, read once.
fn requested() -> bool {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 4];
    let length = switches::setting(KEY, &mut text) as usize;
    let ntdll = (*b"ntdll.dll\0").map(u16::from);
    let read =
        wanted(text.get(..length).unwrap_or(&[]), || os::export(&ntdll, c"wine_get_version").is_some());
    MODE.store(u32::from(read), Relaxed);
    read
}

/// A job thread's `WaitForSingleObject(semaphore, INFINITE)`.
extern "C" fn wait(semaphore: *mut c_void, milliseconds: u32) -> u32 {
    let Some(semaphore) = Handle::from_raw(semaphore) else { return WAIT_FAILED };
    let Some(sleep) = SLEEP.get() else { return semaphore.wait(milliseconds) };
    if let Some(worker) = place(&KNOWN, os::thread_id())
        && worker.came.load(Relaxed) == 0
    {
        worker.came.store(1, Relaxed);
        CAME.fetch_add(1, Release);
    }
    COUNT.wait(semaphore, &sleep)
}

/// X4's `ReleaseSemaphore(semaphore, jobs, NULL)`.
extern "C" fn release(semaphore: *mut c_void, jobs: i32, _before: *mut i32) -> i32 {
    let Some(semaphore) = Handle::from_raw(semaphore) else { return 0 };
    let Some(sleep) = SLEEP.get() else { return i32::from(semaphore.release(jobs)) };
    i32::from(COUNT.release(semaphore, &sleep, jobs.unsigned_abs()))
}

/// A job thread's `SetThreadPriority(itself, value)`.
extern "C" fn priority(thread: *mut c_void, value: i32) -> i32 {
    let last = place(&KNOWN, os::thread_id()).map(|worker| &worker.priority);
    if COUNT.ours() && last.is_some_and(|last| last.load(Relaxed) == value) {
        KEPT.fetch_add(1, Relaxed);
        return 1;
    }
    let done = Handle::from_raw(thread).is_some_and(|thread| thread.set_priority(value));
    if let Some(last) = last {
        last.store(if done { value } else { UNKNOWN }, Relaxed);
    }
    SET.fetch_add(1, Relaxed);
    i32::from(done)
}

/// X4's job semaphore.
fn semaphore() -> Option<Handle> {
    let raw = image::load_global(&INSTANCE).offset(SEMAPHORE).read::<usize>()?;
    Handle::from_raw(Address::new(raw).as_c().cast())
}

/// X4's five calls become ours; X4's semaphore goes on counting. None: refused, X4's calls stay.
fn install() -> Option<()> {
    let threads = image::load_global(&INSTANCE).offset(WORKERS).read::<u32>()?;
    if !(1..=ROOM as u32).contains(&threads) || semaphore().is_none() {
        return None;
    }
    SLEEP.set(Some(Sleep::find()?));
    KNOWN.iter().for_each(Worker::forget);
    CAME.store(0, Relaxed);
    THREADS.store(threads, Relaxed);
    let ours = [Code::of(wait as Wait), Code::of(release as ReleaseJobs), Code::of(priority as SetPriority)];
    sites::install(ours).then_some(())
}

/// The way changes to ours or back to X4's, on the thread that runs the steps.
fn turn(ours: bool) {
    let (Some(semaphore), Some(sleep)) = (semaphore(), SLEEP.get()) else { return };
    let start = os::now_ns();
    if !ours {
        COUNT.to_x4s(semaphore, &sleep);
    } else if CAME.load(Acquire) < THREADS.load(Relaxed) || !COUNT.to_ours(semaphore, &sleep) {
        return;
    }
    TURNS.fetch_add(1, Relaxed);
    TURNS_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Frame thread, between two steps: the calls once, then the way this step asks for.
pub(crate) fn step_begin(tick: u64) {
    if tick < FIRST_TICK || !requested() {
        return;
    }
    if STATE.load(Relaxed) == UNTRIED {
        STATE.store(if install().is_some() { IN } else { REFUSED }, Relaxed);
    }
    let ours = ab::on(ab::Change::JobWake);
    if STATE.load(Relaxed) == IN && ours != COUNT.ours() {
        turn(ours);
    }
}

/// The gate's stop: X4's semaphore, then X4's calls; false when one is not ours any more.
pub(crate) fn restore() -> bool {
    if STATE.load(Relaxed) != IN {
        return true;
    }
    if COUNT.ours() {
        turn(false);
    }
    let back = sites::restore();
    if back {
        STATE.store(UNTRIED, Relaxed);
    }
    back
}

/// The station's fields of the `PERF_ENGINE` row (cumulative): `jw` 1 the calls are ours, 2 refused; `jw_ours` 1 we
/// count; `jw_came` of `jw_threads` came through. `jw_jobs` > 0 is the proof of work, `jw_woken` is never more,
/// `jw_short` stays 0.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("jw", STATE.load(Relaxed));
    row.uint("jw_ours", u32::from(COUNT.ours()));
    row.uint("jw_threads", THREADS.load(Relaxed));
    row.uint("jw_came", CAME.load(Relaxed));
    for (name, value) in [
        ("jw_jobs", &COUNT.jobs),
        ("jw_woken", &COUNT.woken),
        ("jw_slept", &COUNT.slept),
        ("jw_short", &COUNT.short),
        ("jw_prio_set", &SET),
        ("jw_prio_kept", &KEPT),
        ("jw_turns", &TURNS),
        ("jw_turns_ns", &TURNS_NS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing set: Wine decides, and nobody asks it when the switch is set.
    #[test]
    fn wine_decides_when_nothing_is_set() {
        assert!(wanted(b"", || true) && !wanted(b"", || false) && wanted(b"x", || true));
        assert!(!wanted(b"0", || unreachable!()) && wanted(b"1", || unreachable!()));
    }

    /// Every thread has one place, also when two ids begin at the same; the last place gone, nobody gets another's.
    #[test]
    fn every_thread_has_its_place() {
        let known = [const { Worker::new() }; ROOM];
        for id in (1..=ROOM as u32).map(|i| i * 256) {
            let worker = place(&known, id).expect("a place");
            assert_eq!(
                (worker.thread.load(Relaxed), worker.priority.swap(id as i32, Relaxed)),
                (id, UNKNOWN)
            );
        }
        assert!((1..=ROOM as u32).all(|i| {
            place(&known, i * 256).is_some_and(|worker| worker.priority.load(Relaxed) == (i * 256) as i32)
        }));
        assert!(place(&known, 4).is_none());
        known[3].forget();
        assert!(place(&known, 4).is_some_and(|worker| worker.priority.load(Relaxed) == UNKNOWN));
    }
}
