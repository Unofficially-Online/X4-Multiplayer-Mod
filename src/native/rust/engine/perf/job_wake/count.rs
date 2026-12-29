//! X4's job semaphore as a number of ours and a sleep on its address, and the change between the two ways.
//!
//! X4 takes a job from its queue without looking whether there is one: a wake too many runs an old job again, one too
//! few leaves a job lying, and the step may wait for it. So a wait comes back exactly once for every job, also while
//! the way changes. `word` says in one atomic whose turn it is and how many jobs wait. The change to ours waits for the
//! releases under way at X4's semaphore, puts one token into it for each thread that sleeps there, waits until the
//! last one has left, and counts what came out: what is more than it put in were jobs. A model of these steps went
//! through every order in which three workers, two releases and the change can meet.
use core::ptr::null;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Relaxed, SeqCst},
};

use x4::os;
use x4::thread::{self, Handle, WAIT_FOREVER, WAIT_SIGNALLED};

/// RtlWaitOnAddress: sleeps while the word at the address is the second one (its bytes, no time limit).
type SleepAt = extern "C" fn(*const AtomicU32, *const u32, usize, *const i64) -> i32;
/// RtlWakeAddressSingle and RtlWakeAddressAll.
type Wake = extern "C" fn(*const AtomicU32);

/// `word` while X4's semaphore counts; any other value is the number of jobs nobody has come for.
const X4S: u32 = 1 << 31;
/// More jobs at once than these wake every sleeper.
const ONE_BY_ONE: u32 = 8;

/// The system's sleep on an address.
#[derive(Clone, Copy)]
pub(super) struct Sleep {
    /// Goes to sleep.
    at: SleepAt,
    /// Wakes one sleeper.
    wake: Wake,
    /// Wakes them all.
    wake_all: Wake,
}

impl Sleep {
    /// From ntdll; None where it has none.
    pub(super) fn find() -> Option<Self> {
        let ntdll = (*b"ntdll.dll\0").map(u16::from);
        Some(Self {
            at: os::export(&ntdll, c"RtlWaitOnAddress")?.as_c_fn()?,
            wake: os::export(&ntdll, c"RtlWakeAddressSingle")?.as_c_fn()?,
            wake_all: os::export(&ntdll, c"RtlWakeAddressAll")?.as_c_fn()?,
        })
    }
}

/// The number, and what the change between the two ways needs.
pub(super) struct Count {
    /// See `X4S`.
    word: AtomicU32,
    /// Threads asleep at `word`, or about to be.
    asleep: AtomicU32,
    /// Threads at X4's semaphore.
    inside: AtomicU32,
    /// Releases under way there.
    releasing: AtomicU32,
    /// Tokens threads brought out of X4's semaphore when it was no longer its turn.
    brought: AtomicU32,
    /// Jobs counted here.
    pub(super) jobs: AtomicU64,
    /// Sleeps at `word`.
    pub(super) slept: AtomicU64,
    /// Wakes of one thread.
    pub(super) woken: AtomicU64,
    /// Changes in which fewer tokens came out than went in (must stay 0).
    pub(super) short: AtomicU64,
}

impl Count {
    /// X4's semaphore counts.
    pub(super) const fn new() -> Self {
        Self {
            word: AtomicU32::new(X4S),
            asleep: AtomicU32::new(0),
            inside: AtomicU32::new(0),
            releasing: AtomicU32::new(0),
            brought: AtomicU32::new(0),
            jobs: AtomicU64::new(0),
            slept: AtomicU64::new(0),
            woken: AtomicU64::new(0),
            short: AtomicU64::new(0),
        }
    }

    /// It is our turn.
    pub(super) fn ours(&self) -> bool {
        self.word.load(SeqCst) != X4S
    }

    /// A job thread waits for a job; the answer is WaitForSingleObject's.
    pub(super) fn wait(&self, semaphore: Handle, sleep: &Sleep) -> u32 {
        loop {
            let now = self.word.load(SeqCst);
            if now == X4S {
                if let Some(answer) = self.wait_at(semaphore) {
                    return answer;
                }
            } else if now == 0 {
                self.asleep.fetch_add(1, SeqCst);
                (sleep.at)(&raw const self.word, &raw const now, size_of::<u32>(), null());
                self.asleep.fetch_sub(1, SeqCst);
                self.slept.fetch_add(1, Relaxed);
            } else if self.word.compare_exchange(now, now - 1, SeqCst, SeqCst).is_ok() {
                return WAIT_SIGNALLED;
            }
        }
    }

    /// One wait at X4's semaphore. None: it is no longer its turn, and the token is `to_ours`' to count.
    fn wait_at(&self, semaphore: Handle) -> Option<u32> {
        self.inside.fetch_add(1, SeqCst);
        let mut answer = None;
        if !self.ours() {
            let got = semaphore.wait(WAIT_FOREVER);
            if got != WAIT_SIGNALLED || !self.ours() {
                answer = Some(got);
            } else {
                self.brought.fetch_add(1, SeqCst);
            }
        }
        self.inside.fetch_sub(1, SeqCst);
        answer
    }

    /// `jobs` jobs were queued, or X4 ends (as many as its semaphore holds).
    pub(super) fn release(&self, semaphore: Handle, sleep: &Sleep, jobs: u32) -> bool {
        loop {
            let now = self.word.load(SeqCst);
            if now == X4S {
                if let Some(done) = self.release_at(semaphore, jobs) {
                    return done;
                }
            } else if self.word.compare_exchange(now, now + jobs, SeqCst, SeqCst).is_ok() {
                self.jobs.fetch_add(u64::from(jobs), Relaxed);
                self.wake(sleep, jobs);
                return true;
            }
        }
    }

    /// One release at X4's semaphore. None: it is no longer its turn.
    fn release_at(&self, semaphore: Handle, jobs: u32) -> Option<bool> {
        self.releasing.fetch_add(1, SeqCst);
        let done = (!self.ours()).then(|| semaphore.release(jobs as i32));
        self.releasing.fetch_sub(1, SeqCst);
        done
    }

    /// `jobs` more are counted: as many sleepers get up, if there are any.
    fn wake(&self, sleep: &Sleep, jobs: u32) {
        if self.asleep.load(SeqCst) == 0 {
            return;
        }
        if jobs > ONE_BY_ONE {
            (sleep.wake_all)(&raw const self.word);
            return;
        }
        for _ in 0..jobs {
            (sleep.wake)(&raw const self.word);
        }
        self.woken.fetch_add(u64::from(jobs), Relaxed);
    }

    /// From here on we count. One thread changes the way, and every sleeper at X4's semaphore came by `wait`: each
    /// gets a token to leave with, so the loop ends. False: X4's semaphore took none, all is as it was.
    pub(super) fn to_ours(&self, semaphore: Handle, sleep: &Sleep) -> bool {
        if self.word.compare_exchange(X4S, 0, SeqCst, SeqCst).is_err() {
            return true;
        }
        until_none(&self.releasing);
        let inside = self.inside.load(SeqCst);
        if inside != 0 && !semaphore.release(inside as i32) {
            self.to_x4s(semaphore, sleep);
            return false;
        }
        until_none(&self.inside);
        let mut tokens = self.brought.swap(0, SeqCst);
        while semaphore.wait(0) == WAIT_SIGNALLED {
            tokens += 1;
        }
        self.short.fetch_add(u64::from(tokens < inside), Relaxed);
        let jobs = tokens.saturating_sub(inside);
        jobs == 0 || self.release(semaphore, sleep, jobs)
    }

    /// X4's semaphore counts again, the jobs nobody has come for with it.
    pub(super) fn to_x4s(&self, semaphore: Handle, sleep: &Sleep) {
        let jobs = self.word.swap(X4S, SeqCst);
        if jobs != X4S {
            let _ = jobs == 0 || semaphore.release(jobs as i32);
            (sleep.wake_all)(&raw const self.word);
        }
    }
}

/// Until the last of `count` has left; each is on its way.
fn until_none(count: &AtomicU32) {
    while count.load(SeqCst) != 0 {
        let _ = thread::yield_now();
    }
}

#[cfg(all(test, windows))]
mod tests {
    extern crate std;

    use core::sync::atomic::AtomicBool;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use super::*;

    /// The semaphore, for another thread.
    fn handle(raw: usize) -> Handle {
        Handle::from_raw(raw as *mut _).expect("a semaphore")
    }

    /// X4's most jobs, its semaphore's limit.
    const MOST: i32 = 0x8000;

    /// Jobs queued at X4's semaphore are taken over, those left go back, and no count is lost on the way.
    #[test]
    fn the_jobs_change_over_with_the_way() {
        let (count, sleep) = (Count::new(), Sleep::find().expect("ntdll"));
        let semaphore = thread::semaphore_create(0, MOST).expect("a semaphore");
        for _ in 0..3 {
            assert!(count.release(semaphore, &sleep, 1));
        }
        assert_eq!(count.wait(semaphore, &sleep), WAIT_SIGNALLED);
        assert!(count.to_ours(semaphore, &sleep) && count.ours());
        assert_eq!((count.word.load(SeqCst), semaphore.wait(0)), (2, thread::WAIT_TIMED_OUT));
        assert!(count.release(semaphore, &sleep, 1));
        assert_eq!((count.wait(semaphore, &sleep), count.word.load(SeqCst)), (WAIT_SIGNALLED, 2));
        count.to_x4s(semaphore, &sleep);
        assert_eq!(
            [0; 3].map(|ms| semaphore.wait(ms)),
            [WAIT_SIGNALLED, WAIT_SIGNALLED, thread::WAIT_TIMED_OUT]
        );
        semaphore.close();
    }

    /// Workers as X4 has them (a wait, then a job taken without a look), two threads that queue, and the way changing:
    /// every job is done once, no worker ever comes to an empty queue, and X4's end lets all of them go.
    #[test]
    fn every_job_gets_one_worker() {
        const JOBS: u32 = 100_000;
        for ends_with_ours in [false, true] {
            let (count, sleep) = (Count::new(), Sleep::find().expect("ntdll"));
            let semaphore = thread::semaphore_create(0, MOST).expect("a semaphore");
            let raw = semaphore.raw() as usize;
            let (queue, active) = (Mutex::new(0u32), AtomicBool::new(true));
            let (done, empty) = (AtomicU32::new(0), AtomicU32::new(0));
            std::thread::scope(|scope| {
                for _ in 0..12 {
                    scope.spawn(|| {
                        while active.load(SeqCst) {
                            count.wait(handle(raw), &sleep);
                            if !active.load(SeqCst) {
                                break;
                            }
                            let mut queued = queue.lock().expect("the queue");
                            let there = *queued != 0;
                            *queued = queued.saturating_sub(1);
                            drop(queued);
                            (if there { &done } else { &empty }).fetch_add(1, SeqCst);
                        }
                    });
                }
                for _ in 0..2 {
                    scope.spawn(|| {
                        for i in 0..JOBS / 2 {
                            let mut queued = queue.lock().expect("the queue");
                            *queued += 1;
                            count.release(handle(raw), &sleep, 1);
                            drop(queued);
                            if i % 64 == 0 {
                                std::thread::sleep(Duration::from_micros(200));
                            }
                        }
                    });
                }
                let start = Instant::now();
                let (mut turns, mut turned) = (0, true);
                while done.load(SeqCst) + empty.load(SeqCst) < JOBS
                    && start.elapsed() < Duration::from_secs(60)
                {
                    turned &= count.to_ours(semaphore, &sleep);
                    std::thread::sleep(Duration::from_micros(200));
                    count.to_x4s(semaphore, &sleep);
                    std::thread::sleep(Duration::from_micros(100));
                    turns += 1;
                }
                if ends_with_ours {
                    count.to_ours(semaphore, &sleep);
                }
                let result = (done.load(SeqCst), empty.load(SeqCst));
                active.store(false, SeqCst);
                assert!(count.release(semaphore, &sleep, MOST as u32));
                assert_eq!(result, (JOBS, 0), "after {turns} changes");
                assert_eq!(count.short.load(Relaxed), 0);
                assert!(turned && turns > 10, "{turns}");
            });
            semaphore.close();
        }
    }
}
