//! X4MP_ROUTES_BESIDE: the routes ships asked for are worked out beside the menus and the picture, not while the step stands.
//! X4 has a thread of its own for them. It reads the live world, so the gate lets it run at two fixed places of a step and
//! waits for it there: before the path pass and behind it (`queue_apply`). In a sector with some 400 ships near players
//! that stood at 1 to 5 ms in every step (a round of four players, 1 Jan 2027, 49 s in 42,300 steps).
//!   0 (unset)  off: both places as before.
//!   1          what waits behind the path pass is worked out at the new place, the frame thread waits for it there: the
//!              same simulation as 2, nothing runs beside it.
//!   2          beside X4's menus and the picture.
//!   1/2        client 1's and the others' value (a test of two).
//! 1 and 2 are one simulation and another than 0, so every client of a session needs the same value or, for a test, 1 and 2
//! side by side. By turns in one game: X4MP_AB_OF=routes_beside turns 2 into 1.
//!
//! The place is `step_window`'s: from behind the probe's step until right before X4's job engine, which makes ships. In between
//! nothing of the world moves, and the next step's pass, the first that takes the routes up, begins behind it, as it did.
//! No route comes later for it (READING): both kinds of flight model take a finished one up in their own update alone, and that
//! runs in the path pass; a route asked for in a step is there for the next step's pass at either place, for a player's ship as
//! for every other. `rb_later` would say otherwise. What differs from 0 is the world a route is worked out from: the bodies of
//! the collisions stand where this step has put them, not the last one.
//!
//! The places of objects are the same as before (READING): X4 keeps two sets of them, the newest and the published one. Its
//! own helpers, this thread too, read the published one, and that is the last step's until the next step begins. Our display
//! layers put drawn places into the newest only. Should both ever be one set here, the routes are worked out before the menus
//! begin (`rb_one_set`). The thread reads no word of a player's, so their scopes wait for nothing.
//!
//! As before, behind the pass: the step whose end is saved for a joiner (the save has no open request; the gate says so by
//! the phase point). A step without the probe's own step has them worked out right before the job engine, from the same
//! world; a PC may do that alone.
//!
//! Row: rb= the mode; rb_steps the steps with routes worked out at the new place; rb_wait_ns the frame thread's wait at its
//! end, rb_late those begun there only, rb_head those left for the next step's head (must be 0), rb_one_set; rb_ways the
//! routes worked out at the new place, rb_longest the most steps from the one a route was asked for in to the first pass that
//! could take it up (1, as with 0), rb_later the updates of a flight model that ran while routes were open at the new place:
//! each might have taken one up with 0 that it has to do without here (must be 0, then no route came a step later).
use core::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::component::global::{VIEW_CACHE_INDEX, VIEW_CACHE_LATEST_INDEX};
use x4::{Cell, Row, gate, image, os};

use super::queue_apply::{Point, begin_beside, drain, end_beside, jobs_run};
use crate::perf::ab::{self, Change};
use crate::perf::step_window::{self, User};
use crate::perf::{pipe_path, switches};

/// Off.
const OFF: u32 = 0;
/// At the new place, waited for there.
const HERE: u32 = 1;
/// The last value.
const BESIDE: u32 = 2;

/// This session's mode.
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// Why the arm refused ("" otherwise).
static REFUSED: Cell<&'static str> = Cell::new("");
/// What this step's path pass and scripts have asked for waits for the new place.
static LEFT: AtomicBool = AtomicBool::new(false);
/// The calculator runs beside the frame thread.
static OUT: AtomicBool = AtomicBool::new(false);
/// Steps with routes worked out at the new place.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// The frame thread's wait at the end of the new place, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Steps whose routes were begun right before the job engine.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Steps whose routes were left for the head of the next one.
static HEAD: AtomicU64 = AtomicU64::new(0);
/// Steps in which the newest places were the published ones already.
static ONE_SET: AtomicU64 = AtomicU64::new(0);
/// Routes worked out at the new place.
static WAYS: AtomicU64 = AtomicU64::new(0);
/// The step whose routes were left last.
static LEFT_IN: AtomicU64 = AtomicU64::new(0);
/// The most steps from there to the first pass that could take one up.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// The jobs run until the calculator was let go beside the frame thread.
static BEFORE: AtomicI64 = AtomicI64::new(0);
/// Updates of a flight model with routes open.
static LATER: AtomicU64 = AtomicU64::new(0);

/// The mode for the arm: what the switch asks for, or why it cannot be had.
fn with_early(asked: Option<u32>, early: bool) -> Result<u32, &'static str> {
    match asked {
        None => Err("value"),
        Some(OFF) => Ok(OFF),
        Some(_) if early => Err("path_early"),
        Some(mode) => Ok(mode),
    }
}

/// What the switch asks for (None: a value that is none).
fn asked() -> Option<u32> {
    let mut text = [0u8; 20];
    let length = switches::setting(c"X4MP_ROUTES_BESIDE", &mut text) as usize;
    if length == 0 {
        return Some(OFF);
    }
    pipe_path::one_or_two(
        text.get(..length)?,
        crate::determinism::navigation::path_determinism::client_slot(),
    )
}

/// At the arm of the path pass's parts (nothing admitted yet).
pub(crate) fn arm() {
    for counter in [&STEPS, &WAIT_NS, &LATE, &HEAD, &ONE_SET, &WAYS, &LEFT_IN, &LONGEST, &LATER] {
        counter.store(0, Relaxed);
    }
    LEFT.store(false, Relaxed);
    OUT.store(false, Relaxed);
    let mode = with_early(asked(), pipe_path::early::asks());
    let armed = match mode {
        Ok(OFF) => Ok(OFF),
        Ok(mode) if step_window::arm(User::Routes, || (), before_jobs) => Ok(mode),
        Ok(_) => Err("window"),
        Err(why) => Err(why),
    };
    REFUSED.set(armed.err().unwrap_or(""));
    MODE.store(armed.unwrap_or(OFF), Release);
}

/// The switch was asked for and could not be had: another simulation than the other clients'.
pub(crate) fn refused() -> bool {
    !REFUSED.get().is_empty()
}

/// The place in the step is still ours, or nothing is armed (the tick check).
pub(crate) fn owned() -> bool {
    MODE.load(Relaxed) == OFF || step_window::owned()
}

/// The gate's stop: the place given back. The phase opens for good right behind it (`hook_restore`).
pub(crate) fn restore() -> bool {
    LEFT.store(false, Relaxed);
    OUT.store(false, Relaxed);
    MODE.swap(OFF, Relaxed) == OFF || step_window::restore(User::Routes)
}

/// The calculator runs beside the frame thread, and our display layers may change the newest places meanwhile.
pub(crate) fn is_out() -> bool {
    OUT.load(Acquire)
}

/// Behind the path pass: whether what was asked for waits for the new place.
pub(super) fn leaves() -> bool {
    let waits = MODE.load(Acquire) != OFF;
    if waits {
        LEFT_IN.store(gate::tick(), Relaxed);
        LEFT.store(true, Relaxed);
    }
    waits
}

/// A flight model's update begins (the path pass's threads, or whoever else there is): with routes open it could miss one.
#[inline]
pub(crate) fn model_moves() {
    if LEFT.load(Relaxed) || OUT.load(Relaxed) {
        LATER.fetch_add(1, Relaxed);
    }
}

/// C's `x4beside_model_moves` (determinism/flight/flight.h, whose C half the library takes).
mod to_c {
    x4::c_api_function! { [] x4beside model_moves() = super::model_moves() }
}

/// Routes left in step `left_in` are there at the end of step `tick`, or at its head before its own pass: the steps from
/// the asking to the first pass that can take them up.
const fn steps_to_a_pass(left_in: u64, tick: u64, at_head: bool) -> u64 {
    tick.saturating_sub(left_in) + !at_head as u64
}

/// `ways` routes more were worked out at the new place, all of them in time for the next pass or not.
fn done(ways: u64, at_head: bool) {
    if ways != 0 {
        WAYS.fetch_add(ways, Relaxed);
        LONGEST.fetch_max(steps_to_a_pass(LEFT_IN.load(Relaxed), gate::tick(), at_head), Relaxed);
    }
}

/// Whether X4's two sets of places are one at the moment.
fn is_one_set() -> bool {
    let index = |global| image::read_global::<u32>(global).map(|index| index & 1);
    index(&VIEW_CACHE_INDEX) == index(&VIEW_CACHE_LATEST_INDEX)
}

/// Behind the probe's step, ahead of X4's own menus (frame thread).
pub(crate) fn behind_step() {
    if !LEFT.load(Relaxed) || !gate::on_frame_thread() || !LEFT.swap(false, Relaxed) {
        return; // (off: one load, the gate is not asked)
    }
    let one_set = is_one_set();
    ONE_SET.fetch_add(u64::from(one_set), Relaxed);
    let beside = MODE.load(Relaxed) == BESIDE && !one_set && ab::on(Change::RoutesBeside);
    if !beside {
        STEPS.fetch_add(1, Relaxed);
        let start = os::now_ns();
        let before = jobs_run();
        let _ = drain(Point::Window); // (false: the next check of the tick stops the gate)
        WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        done((jobs_run() - before) as u64, false);
    } else {
        BEFORE.store(jobs_run(), Relaxed);
        if begin_beside() {
            STEPS.fetch_add(1, Relaxed);
            OUT.store(true, Release);
        }
    }
}

/// Right before X4's job engine (frame thread): what runs beside is waited for; what was not begun yet is worked out here.
fn before_jobs() {
    home(&LATE, false);
}

/// The head of the next step: nothing is left or out any more. False: refused, the gate stops.
pub(super) fn at_head() -> bool {
    home(&HEAD, true)
}

/// Nothing left, nothing out; `begun_here` counts what had to be begun for it.
fn home(begun_here: &AtomicU64, at_head: bool) -> bool {
    let (left, out) = (LEFT.swap(false, Relaxed), OUT.load(Relaxed));
    if !left && !out {
        return true;
    }
    let start = os::now_ns();
    let (before, is_empty) = if out {
        let is_empty = end_beside();
        OUT.store(false, Release);
        (BEFORE.load(Relaxed), is_empty)
    } else {
        begun_here.fetch_add(1, Relaxed);
        let before = jobs_run();
        (before, drain(Point::Window))
    };
    WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    done((jobs_run() - before) as u64, at_head);
    is_empty
}

/// The row's fields, only with the switch asked for.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == OFF && !refused() {
        return;
    }
    row.uint("rb", mode);
    if refused() {
        row.text("rb_refused", REFUSED.get());
    }
    for (name, counter) in [
        ("rb_steps", &STEPS),
        ("rb_wait_ns", &WAIT_NS),
        ("rb_late", &LATE),
        ("rb_head", &HEAD),
        ("rb_one_set", &ONE_SET),
        ("rb_ways", &WAYS),
        ("rb_longest", &LONGEST),
        ("rb_later", &LATER),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 and 2 are had alone, never with the early path pass, whose places for the routes are others; no value, no part.
    #[test]
    fn the_early_path_pass_excludes_it() {
        assert_eq!(with_early(Some(OFF), true), Ok(OFF));
        assert_eq!(with_early(Some(BESIDE), false), Ok(BESIDE));
        assert_eq!(with_early(Some(HERE), true), Err("path_early"));
        assert_eq!(with_early(None, false), Err("value"));
    }

    /// A route asked for in step 7 is there for the pass of step 8, whether it is done at the end of 7 or at the head of 8; one
    /// that stays open for a whole step more is seen.
    #[test]
    fn the_first_pass_that_can_take_a_route_up_is_counted() {
        assert_eq!(steps_to_a_pass(7, 7, false), 1);
        assert_eq!(steps_to_a_pass(7, 8, true), 1);
        assert_eq!(steps_to_a_pass(7, 8, false), 2);
    }

    /// Off: nothing is left behind the pass, and neither place of the window finds anything to do.
    #[test]
    fn off_changes_nothing() {
        assert!(!leaves() && !is_out());
        behind_step();
        before_jobs();
        assert!(at_head());
        assert!(owned() && !refused());
        model_moves();
        assert_eq!(LATER.load(Relaxed), 0);
        assert_eq!([&STEPS, &LATE, &HEAD].map(|counter| counter.load(Relaxed)), [0; 3]);
    }
}
