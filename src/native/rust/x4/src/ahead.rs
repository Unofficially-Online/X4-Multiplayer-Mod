//! Work beside the frame thread inside one step (X4MP_PIPE_CHECKS parts 32 and 64): a lane has one thread of its own,
//! which runs one job the frame thread hands it and later waits for. The jobs only read the settled world and write
//! their own results, so where they run changes no result. No clock and no "is it ready" selects anything: a late job
//! is waited for, one its thread has not begun is run by the frame thread itself.
use core::ffi::c_int;
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::thread::{self, Handle, WAIT_FOREVER};
use crate::{Address, float, os};

/// The lanes: the motion digest (C), the census's part of a step (Rust), a second one of the motion digest, and what the
/// bulk lane sends (C).
pub const LANES: usize = 4;
/// The motion digest's lane.
pub const MOTION: usize = 0;
/// The census's lane.
pub const CENSUS: usize = 1;
/// The motion digest's second lane, when its spaces are walked in pieces (X4MP_V3_PROBE part 16).
pub const MOTION_TWO: usize = 2;
/// The bulk lane's datagrams, a portion a job (X4MP_V3_PROBE part 32).
pub const SENDS: usize = 3;
/// Milliseconds `settle` waits at most: a process that ends may have ended the lane's thread inside a job.
const SETTLE_MS: i64 = 200;

/// No job.
const IDLE: u32 = 0;
/// Handed over, not begun.
const QUEUED: u32 = 1;
/// The lane's thread runs it.
const RUNNING: u32 = 2;
/// Run to its end by the lane's thread.
const DONE: u32 = 3;
/// Looks at a running job before the frame thread gives its processor away between two looks.
const SPINS: u32 = 20_000;
/// The stack a lane's thread reserves (the census's part keeps its rows on it).
const STACK: usize = 1 << 20;

/// What a lane runs.
pub type Job = extern "C" fn();

/// One lane. `state` publishes the job to the thread and the results back.
struct Lane {
    /// IDLE, QUEUED, RUNNING or DONE.
    state: AtomicU32,
    /// The job's address.
    job: AtomicUsize,
    /// The frame thread's float control word, the job's too.
    csr: AtomicU32,
    /// The thread's wake event, 0 before the first job.
    wake: AtomicUsize,
    /// Jobs the lane's thread ran.
    beside: AtomicU64,
    /// Jobs the frame thread ran because the thread had not begun.
    taken: AtomicU64,
    /// Counter ticks the lane's thread worked.
    worked: AtomicU64,
    /// Counter ticks the frame thread waited.
    waited: AtomicU64,
    /// Results that differed from the same work at its own place (a compared lane).
    differs: AtomicU64,
}

/// The lanes, their threads made at the first job and parked for the process's life (the DLL is pinned).
static LANE: [Lane; LANES] = [const {
    Lane {
        state: AtomicU32::new(IDLE),
        job: AtomicUsize::new(0),
        csr: AtomicU32::new(0),
        wake: AtomicUsize::new(0),
        beside: AtomicU64::new(0),
        taken: AtomicU64::new(0),
        worked: AtomicU64::new(0),
        waited: AtomicU64::new(0),
        differs: AtomicU64::new(0),
    }
}; LANES];
/// A bit per lane that may start.
static ON: AtomicU32 = AtomicU32::new(0);
/// Spin iterations before yielding in `join` (`SPINS` by default; `0` yields immediately).
static SPIN_LIMIT: AtomicU32 = AtomicU32::new(SPINS);

/// The lanes that may start from now on (a bit each); set between two steps. A job under way is still joined.
pub fn allow(lanes: u32) {
    ON.store(lanes, Ordering::Relaxed);
}

/// Set the spin-loop bound before `SwitchToThread` inside `join` (`0` yields immediately).
pub fn set_spin_limit(limit: u32) {
    SPIN_LIMIT.store(limit, Ordering::Relaxed);
}

/// The job behind `lane`'s address.
fn job_of(lane: &Lane) -> Job {
    let at = lane.job.load(Ordering::Relaxed);
    // SAFETY: only `start` writes the address, from a Job, before the state leaves IDLE.
    unsafe { core::mem::transmute::<usize, Job>(at) }
}

/// A lane's thread: one job a wake.
extern "system" fn run(argument: Address) -> u32 {
    let lane = &LANE[argument.value()];
    let Some(wake) = Handle::from_raw(lane.wake.load(Ordering::Acquire) as *mut _) else {
        return 1;
    };
    loop {
        wake.wait(WAIT_FOREVER);
        if lane.state.compare_exchange(QUEUED, RUNNING, Ordering::SeqCst, Ordering::Relaxed).is_err() {
            continue; // the frame thread took it
        }
        float::set_mxcsr(lane.csr.load(Ordering::Relaxed));
        let from = os::performance_counter();
        job_of(lane)();
        lane.worked.fetch_add((os::performance_counter() - from) as u64, Ordering::Relaxed);
        lane.beside.fetch_add(1, Ordering::Relaxed);
        lane.state.store(DONE, Ordering::Release);
    }
}

/// The lane's wake event, its thread made at the first call; None when Windows refuses either.
fn wake_of(at: usize) -> Option<Handle> {
    let lane = &LANE[at];
    if let Some(wake) = Handle::from_raw(lane.wake.load(Ordering::Relaxed) as *mut _) {
        return Some(wake);
    }
    let wake = thread::event_create(false, false)?;
    lane.wake.store(wake.raw() as usize, Ordering::Release);
    let Some(made) = thread::start(STACK, run, Address::new(at), thread::STACK_RESERVATION) else {
        lane.wake.store(0, Ordering::Relaxed);
        wake.close();
        return None;
    };
    // A job is a fraction of a millisecond the frame thread may wait for: X4's own workers must not push it aside.
    made.set_priority(thread::PRIORITY_ABOVE_NORMAL);
    Some(wake)
}

/// Hand `job` to the lane (frame thread); false: not allowed or no thread, the caller does the work at its place.
pub fn start(at: usize, job: Job) -> bool {
    if ON.load(Ordering::Relaxed) >> at & 1 == 0 {
        return false;
    }
    let Some(wake) = wake_of(at) else {
        return false;
    };
    join(at); // a frame that broke off left one behind
    let lane = &LANE[at];
    lane.job.store(job as usize, Ordering::Relaxed);
    lane.csr.store(float::mxcsr(), Ordering::Relaxed);
    lane.state.store(QUEUED, Ordering::Release);
    wake.set();
    true
}

/// The lane's job has run when this returns true (frame thread); false: it had none.
pub fn join(at: usize) -> bool {
    let lane = &LANE[at];
    if lane.state.load(Ordering::Relaxed) == IDLE {
        return false;
    }
    if lane.state.compare_exchange(QUEUED, IDLE, Ordering::Acquire, Ordering::Relaxed).is_ok() {
        job_of(lane)();
        lane.taken.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    if lane.state.load(Ordering::Acquire) != DONE {
        let from = os::performance_counter();
        let limit = SPIN_LIMIT.load(Ordering::Relaxed);
        let mut looks = 0u32;
        while lane.state.load(Ordering::Acquire) != DONE {
            looks += 1;
            if limit == 0 || looks > limit {
                thread::switch_to_thread();
            } else {
                core::hint::spin_loop();
            }
        }
        lane.waited.fetch_add((os::performance_counter() - from) as u64, Ordering::Relaxed);
    }
    lane.state.store(IDLE, Ordering::Relaxed);
    true
}

/// No job of the lane is under way when this returns, unless it takes longer than `SETTLE_MS` (any thread). One handed over
/// and not begun stays so: whoever takes away what the jobs use does that first, and the job looks for it once it has begun.
pub fn settle(at: usize) {
    let lane = &LANE[at];
    let until = os::performance_counter() + os::performance_frequency() * SETTLE_MS / 1_000;
    while lane.state.load(Ordering::SeqCst) == RUNNING && os::performance_counter() < until {
        thread::switch_to_thread();
    }
}

/// A lane's counts: jobs run beside the frame thread, jobs it took back, microseconds worked and waited, results
/// that differed.
pub fn counts(at: usize) -> [u64; 5] {
    let lane = &LANE[at];
    let rate = os::performance_frequency().max(1) as u64;
    let us = |ticks: &AtomicU64| ticks.load(Ordering::Relaxed) * 1_000_000 / rate;
    let (beside, taken) = (lane.beside.load(Ordering::Relaxed), lane.taken.load(Ordering::Relaxed));
    [beside, taken, us(&lane.worked), us(&lane.waited), lane.differs.load(Ordering::Relaxed)]
}

/// `start` for the C gate: 1 handed over.
#[unsafe(no_mangle)]
pub extern "C" fn x4_ahead_start(lane: u32, job: Job) -> c_int {
    c_int::from((lane as usize) < LANES && start(lane as usize, job))
}

/// `join` for the C gate: 1 the job has run.
#[unsafe(no_mangle)]
pub extern "C" fn x4_ahead_join(lane: u32) -> c_int {
    c_int::from((lane as usize) < LANES && join(lane as usize))
}

/// `settle` for the C gate.
#[unsafe(no_mangle)]
pub extern "C" fn x4_ahead_settle(lane: u32) {
    if (lane as usize) < LANES {
        settle(lane as usize);
    }
}

/// A compared lane's result differed (the C gate).
#[unsafe(no_mangle)]
pub extern "C" fn x4_ahead_differs(lane: u32) {
    if let Some(lane) = LANE.get(lane as usize) {
        lane.differs.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicU32, Ordering};

    use super::{CENSUS, allow, counts, join, settle, start};

    static RAN: AtomicU32 = AtomicU32::new(0);

    extern "C" fn job() {
        RAN.fetch_add(1, Ordering::Relaxed);
    }

    /// Every job handed over has run once when `join` returns, whoever ran it; none without leave.
    #[test]
    fn each_job_runs_once() {
        assert!(!start(CENSUS, job) && !join(CENSUS));
        allow(1 << CENSUS);
        for i in 1..=2_000 {
            assert!(start(CENSUS, job));
            if i % 3 == 0 {
                core::hint::spin_loop();
            }
            if i % 5 == 0 {
                settle(CENSUS); // not under way behind it: begun and done, or not begun
            }
            assert!(join(CENSUS) && !join(CENSUS));
            assert_eq!(RAN.load(Ordering::Relaxed), i);
        }
        assert!(start(CENSUS, job) && start(CENSUS, job)); // the first is run before the second is handed over
        allow(0);
        assert!(join(CENSUS) && !start(CENSUS, job));
        assert_eq!(RAN.load(Ordering::Relaxed), 2_002);
        let [beside, taken, ..] = counts(CENSUS);
        assert_eq!(beside + taken, 2_002);
    }
}
