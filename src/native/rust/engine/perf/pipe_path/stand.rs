//! X4MP_PIPE_PATH=3: the pass lays out its batches as in 2, then stands still until X4's event phase is over, and its
//! ships are updated beside the ship movement only. The events change ships' zones, poses and velocities; in 2 the
//! first of them ends the overlap (the frame thread waits for the whole pass), here they come before the pass reads.
//! The pass goes on at X4's Move call, the first one after the events, or before that at the first thing that a
//! standing pass must not see or would block: an object taken away, a temp zone's end, an agent made or removed
//! (the pass holds the pathing manager's lock for reading, those two want it for writing). Each is a fixed point of
//! the step's own order, the same on every client; no clock chooses.
//! Rows: pipe_stood passes told to stand, pipe_stand_ns how long the pathing thread stood, pipe_stand_early those
//! sent on before Move, pipe_stand_let changes in the events that waited for nothing.
use core::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Row, gate, os};

use crate::determinism::navigation::path_parallel::c_api;

/// The released pass stands still, or will once its batches are laid out.
static STANDS: AtomicBool = AtomicBool::new(false);
/// Passes told to stand.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// The pathing thread's time standing, ns.
static NS: AtomicU64 = AtomicU64::new(0);
/// Passes sent on before Move.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// Changes in the events that waited for nothing.
static LET: AtomicU64 = AtomicU64::new(0);

/// Spins between two looks at the time.
const SPINS: u32 = 64;
/// A step's events that take this long will not end any more, ns.
const LIMIT_NS: u64 = 5_000_000_000;
/// The gate's stop for that (path_parallel's).
const STOP_STAND: u32 = 242;

/// The counters back to 0, nothing stands (the arm, the restore).
pub(super) fn reset() {
    for count in [&STOOD, &NS, &EARLY, &LET] {
        count.store(0, Relaxed);
    }
    STANDS.store(false, Release);
}

/// Before the release: this step's pass is to stand once it is laid out.
pub(super) fn ask() {
    STOOD.fetch_add(1, Relaxed);
    STANDS.store(true, Release);
}

/// The pass may go on. True: it was still to stand.
pub(super) fn go() -> bool {
    STANDS.load(Relaxed) && STANDS.swap(false, AcqRel)
}

/// `go` for something in the events that cannot wait for Move.
pub(super) fn go_early() {
    if go() {
        EARLY.fetch_add(1, Relaxed);
    }
}

/// A change that the standing pass will read as it is then: true, and counted.
pub(super) fn lets() -> bool {
    let stands = STANDS.load(Acquire);
    if stands {
        LET.fetch_add(1, Relaxed);
    }
    stands
}

/// The pathing thread, its batches laid out, before it reads a ship: here it stands.
pub(crate) fn here() {
    if !STANDS.load(Acquire) {
        return;
    }
    let start = os::now_ns();
    let mut spins = 0u32;
    while STANDS.load(Acquire) && gate::active() {
        spins = spins.wrapping_add(1);
        core::hint::spin_loop();
        if spins.is_multiple_of(SPINS) {
            if os::now_ns().saturating_sub(start) > LIMIT_NS {
                c_api::gate_finish(STOP_STAND);
                break;
            }
            x4::thread::yield_now();
        }
    }
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// The counts.
pub(super) fn status(row: &mut Row<'_>) {
    for (key, value) in [
        ("pipe_stood", &STOOD),
        ("pipe_stand_ns", &NS),
        ("pipe_stand_early", &EARLY),
        ("pipe_stand_let", &LET),
    ] {
        row.u64(key, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Told to stand, a change passes and is counted; sent on, the next one does not.
    #[test]
    fn a_change_passes_only_while_the_pass_stands() {
        reset();
        assert!(!lets() && !go());
        ask();
        assert!(lets() && lets());
        go_early();
        assert!(!lets() && !go());
        assert_eq!((STOOD.load(Relaxed), EARLY.load(Relaxed), LET.load(Relaxed)), (1, 1, 2));
        here(); // sent on: no wait
        ask();
        assert!(go());
        assert_eq!((STOOD.load(Relaxed), EARLY.load(Relaxed)), (2, 1));
        reset();
    }
}
