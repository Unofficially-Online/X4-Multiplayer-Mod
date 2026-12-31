//! The stamps' walk while the pathing pass still runs (X4MP_PIPE_PATH, perf/pipe_path; from own path 4 of 18 Dec).
//! The pass signals its batch layout after its agent sync, and the read bank is still the one the last swap left.
//! So the ordered controller walk can be finished before Move refreshes a controller lazily, and the pass's
//! completion token is not needed for it. In path_release's order: the list and the plain stamps (beside the
//! radar pass), then, the radar joined, X4's refresh for the controllers that post events.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::navigation_controller;
use x4::thread::{Handle, WAIT_SIGNALLED, wait_any};
use x4::{Address, Ordering, Row, image, os};

use super::super::path_parallel::leavers_alone;
use super::state::STATE;
use super::{c_api, list_compute, rest_apply, stamps_write, types};

/// Walks finished beside the pass.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Passes that were over without a layout (X4's inline fallback): the ordinary walk follows.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Passes named over whose layout was there all the same (row 284; 0 on Windows).
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// A test's races given up for a ship that leaves its dock (`token_first`).
static GAVE_WAY: AtomicU64 = AtomicU64::new(0);
/// How `plain` looks (the arm).
static LOOK_AGAIN: AtomicBool = AtomicBool::new(true);
/// A test's race every so many hundred looks, 0 never (the arm).
static RACE: AtomicU32 = AtomicU32::new(0);
/// A test's race looks this often whether such a ship is there, ms.
const RACE_LOOK_MS: u32 = 1;
/// Looks of this session.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Time waited for the layout, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// The list and the plain stamps, ns.
static PLAIN_NS: AtomicU64 = AtomicU64::new(0);
/// X4's refresh for the rest, ns.
static REST_NS: AtomicU64 = AtomicU64::new(0);
/// Refused walks (each stops the session).
static FAILED: AtomicU64 = AtomicU64::new(0);

/// What the wait for the layout found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Layout {
    /// The batches are laid out; the pass still holds its token.
    Ready,
    /// The pass is over and laid out nothing: its token was TAKEN here.
    Over,
    /// Neither came in time, or there is nothing to wait for.
    Failed,
}

/// One look for the layout.
#[derive(Clone, Copy)]
struct Look {
    /// A pass named over is asked for its layout once more.
    again: bool,
    /// A test: the token first, as a thread held up between Wine's two looks finds it.
    race: bool,
}

/// The counters back to 0 and the two switches (the arm). X4MP_LAYOUT_AGAIN=0: no second look, as before row 284.
/// X4MP_TEST_LAYOUT_RACE=1..9: Wine's race every so many hundred steps, on this client alone.
pub(crate) fn reset(again: bool, race: u32) {
    for count in [&WALKS, &OVER, &AGAIN, &GAVE_WAY, &LOOKS, &WAIT_NS, &PLAIN_NS, &REST_NS, &FAILED] {
        count.store(0, Relaxed);
    }
    LOOK_AGAIN.store(again, Relaxed);
    RACE.store(race, Relaxed);
}

/// The layout first, the token only when there is no layout. Windows answers the lowest signalled index; Wine looks at
/// one after the other, so a thread held up between the two looks for the length of a pass is told of the token though
/// the layout was announced before it (row 284: that step's scripts then ran in X4's place on this PC alone).
fn layout(lists: Option<Handle>, done: Option<Handle>, ms: u32, look: Look) -> Layout {
    let (Some(lists), Some(done)) = (lists, done) else { return Layout::Failed };
    let found = match look.race {
        true if token_first(done, ms, leavers_alone::found) => WAIT_SIGNALLED + 1,
        _ => wait_any(&[lists, done], ms),
    };
    match found {
        WAIT_SIGNALLED => Layout::Ready,
        answer if answer == WAIT_SIGNALLED + 1 => over(lists, done, look.again),
        _ => Layout::Failed,
    }
}

/// A test's race: the pass's token, before anybody looks for the layout. False: it did not come within `ms`, or the pass
/// has a ship that leaves its dock (`leaver`). Such a pass ends only behind this thread's word (`leavers_alone`), so it
/// cannot be over at this place and there is no race to lose. Waited for all the same, the two stood until the limit
/// of 5 s.
fn token_first(done: Handle, ms: u32, leaver: impl Fn() -> bool) -> bool {
    let start = os::now_ns();
    loop {
        if done.wait(ms.min(RACE_LOOK_MS)) == WAIT_SIGNALLED {
            return true;
        }
        if leaver() {
            GAVE_WAY.fetch_add(1, Relaxed);
            return false;
        }
        if os::now_ns().saturating_sub(start) >= u64::from(ms) * 1_000_000 {
            return false;
        }
    }
}

/// The token was taken: the pass is over. Every layout is announced before the token, so one more look without waiting
/// says whether there is one; then the token goes back and the step goes on as every other.
fn over(lists: Handle, done: Handle, again: bool) -> Layout {
    if !again || lists.wait(0) != WAIT_SIGNALLED {
        return Layout::Over;
    }
    AGAIN.fetch_add(1, Relaxed);
    if done.release(1) { Layout::Ready } else { Layout::Failed }
}

/// This step's look; the first pass of a session has no layout, so a test's race never meets it.
fn look() -> Look {
    let every = u64::from(RACE.load(Relaxed)) * 100;
    let step = LOOKS.fetch_add(1, Relaxed) + 1;
    Look { again: LOOK_AGAIN.load(Relaxed), race: every != 0 && step.is_multiple_of(every) }
}

/// Path stamp is on and this step walks (what list_compute::wait asks before it makes the list).
fn walks() -> bool {
    STATE.switches.mode.load(Ordering::Relaxed) == types::MODE_ON
        && c_api::path_det_mask() & c_api::PATH_DET_REFRESH_MASK != 0
        && c_api::path_det_early_every() == 0
}

/// The frame thread, the pass released: its layout, then the list and the plain stamps.
pub(crate) fn plain(manager: Address, done: Option<Handle>, ms: u32) -> Layout {
    let start = os::now_ns();
    let found = if walks() { layout(c_api::ppar_lists_event(), done, ms, look()) } else { Layout::Failed };
    let ready = os::now_ns();
    WAIT_NS.fetch_add(ready.saturating_sub(start), Relaxed);
    match found {
        Layout::Over => {
            OVER.fetch_add(1, Relaxed);
            STATE.counts.inline.bump();
        }
        Layout::Failed => {
            FAILED.fetch_add(1, Relaxed);
        }
        Layout::Ready => {
            let vtable = image::address(navigation_controller::global::VTABLE.rva);
            list_compute::make_list(manager, vtable);
            stamps_write::joined(manager, vtable);
            PLAIN_NS.fetch_add(os::now_ns().saturating_sub(ready), Relaxed);
        }
    }
    found
}

/// After the radar's join: X4's refresh for the rest. False: the plain stamps were not made, or the refresh
/// refused; the whole walk needs a finished pass, so the session stops.
pub(crate) fn rest(manager: Address) -> bool {
    let start = os::now_ns();
    let ok = STATE.step.open.is_set() && rest_apply::frame(manager);
    REST_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    (if ok { &WALKS } else { &FAILED }).fetch_add(1, Relaxed);
    ok
}

/// The read_* fields.
pub(crate) fn status(row: &mut Row<'_>) {
    row.u64("read_early", WALKS.load(Relaxed));
    row.u64("read_over", OVER.load(Relaxed));
    row.u64("read_again", AGAIN.load(Relaxed));
    if RACE.load(Relaxed) != 0 {
        row.u64("read_gave_way", GAVE_WAY.load(Relaxed));
    }
    row.u64("read_wait_ns", WAIT_NS.load(Relaxed));
    row.u64("read_plain_ns", PLAIN_NS.load(Relaxed));
    row.u64("read_rest_ns", REST_NS.load(Relaxed));
    row.u64("read_bad", FAILED.load(Relaxed));
}

/// Private handles only (the arm runs it): no event is no layout, the layout wins over the token and leaves it, a token
/// alone is taken once; a token named first is given back when the layout is there, and kept without the second look.
pub(crate) fn check() -> bool {
    let Some(lists) = x4::thread::event_create(false, false) else { return false };
    let Some(done) = x4::thread::semaphore_create(1, 1) else {
        lists.close();
        return false;
    };
    const PLAIN: Look = Look { again: true, race: false };
    const RACED: Look = Look { again: true, race: true };
    const BLIND: Look = Look { again: false, race: true };
    let ok = layout(None, Some(done), 0, PLAIN) == Layout::Failed
        && layout(Some(lists), None, 0, PLAIN) == Layout::Failed
        && lists.set()
        && layout(Some(lists), Some(done), 0, PLAIN) == Layout::Ready
        && layout(Some(lists), Some(done), 0, PLAIN) == Layout::Over
        && layout(Some(lists), Some(done), 0, PLAIN) == Layout::Failed
        && done.release(1)
        && lists.set()
        && layout(Some(lists), Some(done), 0, RACED) == Layout::Ready
        && layout(Some(lists), Some(done), 0, RACED) == Layout::Over
        && done.release(1)
        && lists.set()
        && layout(Some(lists), Some(done), 0, BLIND) == Layout::Over
        && done.wait(0) != WAIT_SIGNALLED;
    AGAIN.store(0, Relaxed);
    let closed = lists.close();
    done.close() && closed && ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arm's own check, the raced token among it.
    #[test]
    fn a_token_named_first_goes_back_when_the_layout_is_there() {
        assert!(check());
    }

    /// The token that is there is taken; without it the race ends at once for a ship that leaves, else by the clock.
    #[test]
    fn a_tests_race_gives_way_to_a_ship_that_leaves_its_dock() {
        let done = x4::thread::semaphore_create(1, 1).expect("a semaphore");
        assert!(token_first(done, 5_000, || true));
        let start = os::now_ns();
        assert!(!token_first(done, 5_000, || true));
        assert!(os::now_ns() - start < 4_000_000_000);
        assert!(!token_first(done, 2, || false));
        assert!(done.close());
    }

    /// The race comes at every so many hundredth look, never at the first; without the switch at none.
    #[test]
    fn a_tests_race_comes_every_so_many_hundred_looks() {
        reset(true, 2);
        let raced: u32 = (0..600).map(|_| u32::from(look().race)).sum();
        reset(false, 0);
        assert_eq!((raced, look().race, look().again), (3, false, false));
        reset(true, 0);
    }
}
