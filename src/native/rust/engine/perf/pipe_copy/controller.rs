//! X4's UI controller called from outside the UI move. 93 of its 106 methods take the lock the UI move holds from its
//! first to its last instruction. With the UI move on a helper beside the simulation, such a call on the main thread
//! would wait for the helper, and the helper may wait for the main thread. All of them pass one place: X4's import of
//! `EnterCriticalSection`.
//! - A job runs: the main thread joins it first, then takes the lock.
//! - Verify: who comes, by the innermost return addresses (rows `ctl` of the count file).
use core::sync::atomic::{
    AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::ui_controller::proposed::LOCK;
use x4::{Address, Cell, gate, stack};

use super::{fence, wall};
use crate::perf::pipe_events;

/// `EnterCriticalSection`.
pub(super) type Enter = extern "C" fn(Address);

/// The controller's lock, 0 before the first UI move.
static AT: AtomicUsize = AtomicUsize::new(0);
/// Times the main thread took it outside a UI move of its own.
pub(super) static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Those that joined a job first.
pub(super) static JOINED: AtomicU64 = AtomicU64::new(0);
/// Times another thread took it.
pub(super) static OTHERS: AtomicU64 = AtomicU64::new(0);

/// Return addresses kept: the method and its callers.
pub(super) const FRAMES: usize = 5;
/// Different callers kept at most.
const CALLERS: usize = 96;

/// One caller.
#[derive(Clone, Copy)]
pub(super) struct Caller {
    /// The return addresses (9.00), innermost first.
    pub(super) frames: [u32; FRAMES],
    /// Its calls.
    pub(super) calls: u64,
    /// Steps with a call.
    pub(super) steps: u64,
    /// The last of them.
    last: u64,
}

/// The callers seen (main thread).
static SEEN: [Cell<Option<Caller>>; CALLERS] = [const { Cell::new(None) }; CALLERS];

/// The UI move of `controller` (as X4's slot 6 gets it) begins.
pub(super) fn moves(controller: Address) {
    AT.store(controller.offset(LOCK).value(), Release);
}

/// X4 is about to take `lock`: what the wall has to do before.
#[inline]
pub(super) fn before(lock: Address, watched: bool) {
    if lock.value() == AT.load(Acquire) {
        taken(watched);
    }
}

/// The controller's lock is about to be taken.
#[cold]
fn taken(watched: bool) {
    if wall::on_helper() || super::moving() {
        return;
    }
    if !pipe_events::on_main() {
        OTHERS.fetch_add(1, Relaxed);
        return;
    }
    TAKEN.fetch_add(1, Relaxed);
    if wall::busy() {
        JOINED.fetch_add(1, Relaxed);
        fence::join();
    }
    if watched {
        let mut frames = [0; FRAMES];
        stack::unwind_rvas(0, &mut frames);
        keep(&SEEN, frames, gate::tick());
    }
}

/// Count one call of the caller `frames` in step `tick`; nothing when the table is full.
fn keep(seen: &[Cell<Option<Caller>>], frames: [u32; FRAMES], tick: u64) {
    for place in seen {
        let old = place.get().unwrap_or(Caller { frames, calls: 0, steps: 0, last: u64::MAX });
        if old.frames == frames {
            let steps = old.steps + u64::from(old.last != tick);
            return place.set(Some(Caller { frames, calls: old.calls + 1, steps, last: tick }));
        }
    }
}

/// The callers seen so far.
pub(super) fn callers() -> impl Iterator<Item = Caller> {
    SEEN.iter().map_while(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One row per caller; two calls in one step are one step.
    #[test]
    fn callers_are_counted_apart() {
        let seen = [const { Cell::new(None) }; 2];
        let (a, b, c) = ([1, 2, 3, 4, 5], [1, 2, 3, 4, 6], [7; FRAMES]);
        for (frames, tick) in [(a, 10), (a, 10), (b, 10), (a, 11), (c, 11)] {
            keep(&seen, frames, tick);
        }
        let row = |i: usize| seen[i].get().map(|caller| (caller.frames, caller.calls, caller.steps));
        assert_eq!((row(0), row(1)), (Some((a, 3, 2)), Some((b, 1, 1))));
    }
}
