//! The one lock of a list that runs on several threads. Its owner may take it again: X4's functions under it call each
//! other. Short holds, so a waiting thread spins first.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, os, thread};

/// A lock its owner may take again.
struct Turn {
    /// The owner's thread ID, 0 free.
    owner: AtomicU32,
    /// How often the owner has it; the owner's alone.
    depth: Cell<u32>,
}

/// The list's.
static TURN: Turn = Turn::new();

/// Times it was taken from free.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Of those, after a wait.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// The waits' time, nanoseconds.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Time inside, measured in modes 1 and 4 alone.
static HELD_NS: AtomicU64 = AtomicU64::new(0);

impl Turn {
    /// Free.
    const fn new() -> Self {
        Self { owner: AtomicU32::new(0), depth: Cell::new(0) }
    }

    /// Thread `me` takes it when it is free.
    fn try_take(&self, me: u32) -> bool {
        self.owner.load(Relaxed) == 0 && self.owner.compare_exchange(0, me, Acquire, Relaxed).is_ok()
    }

    /// `body` with the lock; the time waited when it was not free.
    fn with<R>(&self, me: u32, body: impl FnOnce() -> R) -> (R, Option<u64>) {
        if self.owner.load(Relaxed) == me {
            self.depth.set(self.depth.get() + 1);
            let out = body();
            self.depth.set(self.depth.get() - 1);
            return (out, None);
        }
        let mut waited = None;
        if !self.try_take(me) {
            let start = os::now_ns();
            let limit = crate::perf::helpers::spin_limit(256);
            let mut spins = 0u32;
            while !self.try_take(me) {
                spins = spins.wrapping_add(1);
                if limit == 0 || spins.is_multiple_of(limit) {
                    thread::switch_to_thread();
                } else {
                    thread::yield_processor();
                }
            }
            waited = Some(os::now_ns().saturating_sub(start));
        }
        let out = body();
        self.owner.store(0, Release);
        (out, waited)
    }
}

/// `body` alone among the threads of the list.
pub(super) fn with<R>(body: impl FnOnce() -> R) -> R {
    let me = os::thread_id();
    let outer = TURN.owner.load(Relaxed) != me;
    let (out, waited) = TURN.with(me, body);
    if outer {
        TAKEN.fetch_add(1, Relaxed);
    }
    if let Some(ns) = waited {
        WAITS.fetch_add(1, Relaxed);
        WAIT_NS.fetch_add(ns, Relaxed);
    }
    out
}

/// `body` timed as time inside the lock (modes 1 and 4, one thread: nothing to wait for).
/// The time is `None` below another one's turn: it is in that one's.
pub(super) fn timed<R>(body: impl FnOnce() -> R) -> (R, Option<u64>) {
    let me = os::thread_id();
    if TURN.owner.load(Relaxed) == me {
        return (TURN.with(me, body).0, None);
    }
    let start = os::now_ns();
    let out = with(body);
    let ns = os::now_ns().saturating_sub(start);
    HELD_NS.fetch_add(ns, Relaxed);
    (out, Some(ns))
}

/// The counts.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("plw_turns", TAKEN.load(Relaxed));
    row.u64("plw_held_ns", HELD_NS.load(Relaxed));
    row.u64("plw_waits", WAITS.load(Relaxed));
    row.u64("plw_wait_ns", WAIT_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// Only one thread at a time is inside, and the owner may go in again.
    #[test]
    fn one_thread_at_a_time_and_the_owner_again() {
        static LOCK: Turn = Turn::new();
        static SUM: Cell<u64> = Cell::new(0);
        std::thread::scope(|scope| {
            for me in 1..=4 {
                scope.spawn(move || {
                    for _ in 0..5_000 {
                        let _ = LOCK.with(me, || LOCK.with(me, || SUM.set(SUM.get() + 1)));
                    }
                });
            }
        });
        assert_eq!((SUM.get(), LOCK.owner.load(Relaxed), LOCK.depth.get()), (20_000, 0, 0));
    }
}
