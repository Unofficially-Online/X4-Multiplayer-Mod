//! The waits inside a pathing pass (X4MP_PATH_SLEEP; default `1`, `stations`; 0: a waiting thread turns for ever).
//!
//! A thread that waits for the others gave its processor away with SwitchToThread, again and again. That hands it only
//! to a thread that stands ready on that very processor. A thread of the pass that lost its own processor to another
//! program stood ready on that one, while the waiting threads kept every other processor of the pass busy with turning:
//! a pass of 5 ms took up to 1.3 seconds. A processor that is free takes a ready thread from any other. So a thread
//! that waited `TURN_US` sleeps now, until what it waits for is said to be there; it looks by itself every
//! `LOOK_AGAIN_MS`, so no wait hangs on that word alone. Who waits changes nothing of the pass's result.
//! History: docs/native/history/path_parallel.md. No C twin; its test is in C's
//! determinism/navigation/tests/test_path_parallel.h (test_ppar_sleep).
use core::ffi::{CStr, c_void};
use core::sync::atomic::{
    AtomicI32, AtomicPtr, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release, SeqCst},
    fence,
};

use x4::thread::{Handle, WAIT_TIMED_OUT, semaphore_create, switch_to_thread, yield_processor};
use x4::{Row, os, perf_hooks};

use super::tables_make::us;
use crate::perf::ab::{self, Change};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PATH_SLEEP";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Spins before a waiting worker gives its time slice away (default mode).
const SPINS_BEFORE_SWITCH: u32 = 256;
/// Extended spin window under `X4MP_OWN_PATH=2` so short barrier waits wake without OS syscall latency.
const SPINS_BEFORE_SWITCH_FAST: u32 = 1024;
/// A thread turns this long before it sleeps, in microseconds: the usual waits of a pass are over before.
const TURN_US: u64 = 1_000;
/// A sleeping thread looks by itself after this long, in milliseconds.
const LOOK_AGAIN_MS: u32 = 2;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// Sleeps since the start.
static SLEPT: AtomicU64 = AtomicU64::new(0);
/// Those that ended by the thread's own clock.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Their time, in microseconds.
static TIME_US: AtomicU64 = AtomicU64::new(0);

/// Threads that wait for the same word.
pub(super) struct Bed {
    /// The semaphore they sleep on; null: none, they turn.
    bell: AtomicPtr<c_void>,
    /// How many of them sleep, or are about to.
    asleep: AtomicI32,
}

/// The helpers, for the pass's next stage.
pub(super) static HELPERS: Bed = Bed::new();
/// The pathing thread, for the helpers' last piece.
pub(super) static PATHING: Bed = Bed::new();

impl Bed {
    /// Nobody sleeps, no semaphore.
    const fn new() -> Self {
        Self { bell: AtomicPtr::new(core::ptr::null_mut()), asleep: AtomicI32::new(0) }
    }

    /// The semaphore, made once.
    fn make(&self) {
        if self.bell.load(Relaxed).is_null()
            && let Some(bell) = semaphore_create(0, i32::MAX)
        {
            self.bell.store(bell.raw(), Release);
        }
    }

    /// Something these threads may wait for has just been written.
    #[inline]
    pub(super) fn wake(&self) {
        fence(SeqCst); // that write before this look; `sleep` has the two the other way round
        let asleep = self.asleep.load(SeqCst);
        if asleep > 0
            && let Some(bell) = Handle::from_raw(self.bell.load(Acquire))
        {
            bell.release(asleep);
        }
    }

    /// The calling thread sleeps unless it is `over`; false: there is nothing to sleep on.
    fn sleep(&self, over: &impl Fn() -> bool) -> bool {
        let Some(bell) = Handle::from_raw(self.bell.load(Acquire)) else {
            return false;
        };
        self.asleep.fetch_add(1, SeqCst);
        fence(SeqCst);
        if !over() {
            let began = os::performance_counter();
            let answer = bell.wait(LOOK_AGAIN_MS);
            SLEPT.fetch_add(1, Relaxed);
            ALONE.fetch_add(u64::from(answer == WAIT_TIMED_OUT), Relaxed);
            TIME_US.fetch_add(us(began, os::performance_counter()), Relaxed);
        }
        self.asleep.fetch_sub(1, SeqCst);
        true
    }
}

/// The switch.
fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = u32::from(text.get(..length) == Some(b"1"));
    SWITCHED.store(value, Relaxed);
    value
}

/// A long wait sleeps in this step.
fn sleeps() -> bool {
    mode() != 0 && ab::on(Change::PathSleep)
}

/// Before a pass, on the pathing thread: what its threads would sleep on.
pub(super) fn ready() {
    if mode() != 0 {
        HELPERS.make();
        PATHING.make();
    }
}

/// The calling thread waits on `bed` until it is `over`. Meanwhile it asks `help` for something to do; true: there was
/// something, and the wait begins anew.
pub(super) fn until(bed: &Bed, over: impl Fn() -> bool, help: impl Fn() -> bool) {
    let limit =
        if perf_hooks::m2_own_path_mode() == 2 { SPINS_BEFORE_SWITCH_FAST } else { SPINS_BEFORE_SWITCH };
    let (mut spins, mut since) = (0u32, 0i64);
    while !over() {
        if help() {
            spins = 0;
            continue;
        }
        if spins < limit {
            yield_processor();
            spins += 1;
            continue;
        }
        if spins == limit {
            since = os::performance_counter();
            spins += 1;
        }
        let long = sleeps() && us(since, os::performance_counter()) >= TURN_US;
        if !(long && bed.sleep(&over)) {
            switch_to_thread();
        }
    }
}

/// The pathing thread waits until it is `over`, the helpers' last piece.
pub(super) fn joined(over: impl Fn() -> bool) {
    until(&PATHING, over, || false);
}

/// PATH_PARALLEL's fields, each PC's own: `sl_slept` above 0 says that a long wait slept.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sl_on", mode()).u64("sl_slept", SLEPT.load(Relaxed));
    row.u64("sl_alone", ALONE.load(Relaxed)).u64("sl_us", TIME_US.load(Relaxed));
}

/// C's `x4psleep_set` (that test): another value of the switch; the one before.
mod to_c {
    x4::c_api_function! { [] x4psleep set(value: u32) -> u32 = super::set(value) }
}

/// The switch set to `value`; what it was.
fn set(value: u32) -> u32 {
    let before = mode();
    SWITCHED.store(value, Relaxed);
    before
}
