//! X4MP_TRAFFIC_EARLY: X4's pass over the traffic of the zones runs beside the menus, the sound and the drawing of its
//! own step. X4 begins it at the end of a frame, and the gate waits for it before the next one starts: 2 to 4 ms in
//! every step the pass runs in (one of four), with nothing beside it.
//! Behind the probe's step (the head of frame slot 6) the world is what the pass will read: every order of a player is
//! carried out, the stand-in cameras of the players' places are written. Until X4's job engine (slot 11), which makes
//! ships, nothing of it changes. So the pass begins there (step_window::behind_step) and is waited for right before slot
//! 11 (`join`), both at fixed places of a step. X4's own start at the frame's end finds the byte held.
//!   0 (unset)  off: X4 begins it at the frame's end, the gate waits.
//!   1          begun early and waited for at once: the same simulation as 2, nothing beside it.
//!   2          beside the menus, the sound and the drawing.
//!   1/2        client 1's and the others' value (a test of two).
//! 1 and 2 are another simulation than 0 (the pass runs ahead of the step's new ships, not behind them), so every client
//! of a session needs the same value or, for a test, 1 and 2 side by side. Where the probe's step did not run by itself
//! (X4MP_PIPE_HUD 0, the first moves of a session) the pass begins at the join and is waited for: the same world, the
//! same pass.
//!
//! What it shares with the drawing, and how:
//! - its events go to X4's queue at the join in the order it posted them (`posts`), never in between the menus' own;
//! - a player's pose is asked behind pose_guard's lock, player 1's as X4 chose it before the start (early_player: the
//!   picture of a later player puts that player's flight words there); the places come from the copy made at the start;
//! - a client whose player has a company of their own has that company in the player faction's place while its menus and
//!   its picture are made. The few questions of the pass that this could change are answered with the simulation's own
//!   (`questions`). A scope of the simulation waits for the pass: it changes a player's own words;
//! - what else a picture's scope swaps (X4's one player object, the menus' words), the pass does not read.
//!
//! PERF_ENGINE row: te= the mode; te_starts passes begun, te_late of those at the join; te_over passes that were over
//! when somebody came to wait; te_wait_ns the waits; te_work_ns the start and the join without the wait; te_scopes the
//! scopes of the simulation that waited for the pass; te_asked=, te_wrong= its questions (`questions`; te_wrong has to be 0/0); te_posts= events kept/made/let go/too many (the last has to be 0); te_half steps of the off half
//! of a comparison (X4MP_AB_OF=traffic_early, never staggered); te_refused.
mod posts;
mod questions;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Address, Cell, Row, gate, os, tls};

use super::ab::{self, Change};
use super::pipe_path::{self, early_player};
use super::step_window::{self, User};
use super::{pose_guard, switches};
use crate::determinism::navigation::path_determinism::client_slot;
use crate::determinism::navigation::path_parallel::c_api;

/// Off.
const OFF: u32 = 0;
/// Begun early, waited for at once.
const HERE: u32 = 1;
/// The gate's stop for a pass that does not end (mass_traffic's).
const STOP_PASS: u32 = 100;

/// This session's value.
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// Why the arm refused ("" otherwise).
static REFUSED: Cell<&'static str> = Cell::new("");
/// A pass was begun and is not joined yet.
static OUT: AtomicBool = AtomicBool::new(false);
/// That pass has been waited for.
static OVER: AtomicBool = AtomicBool::new(false);
/// X4's block of the pass's thread, from the first start on.
static THREAD: AtomicU64 = AtomicU64::new(0);

/// Passes begun by the step.
static STARTS: AtomicU64 = AtomicU64::new(0);
/// Of those, begun at the join.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Passes that were over when somebody came to wait.
static DONE_BEFORE: AtomicU64 = AtomicU64::new(0);
/// The waits, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// The frame thread's own work for it, ns.
static WORK_NS: AtomicU64 = AtomicU64::new(0);
/// Players' scopes of the simulation that waited.
static SCOPES: AtomicU64 = AtomicU64::new(0);
/// Steps of the off half of a comparison.
static HALF: AtomicU64 = AtomicU64::new(0);

/// The pass is waited for at once: nothing runs beside it.
fn nothing_beside() -> bool {
    MODE.load(Relaxed) == HERE
}

/// The value asked for (None: not one of its values).
fn asked() -> Option<u32> {
    let mut text = [0; 16];
    let length = switches::setting(c"X4MP_TRAFFIC_EARLY", &mut text) as usize;
    pipe_path::one_or_two(text.get(..length)?, client_slot())
}

/// At path_parallel's arm (nothing admitted yet): the place before slot 11 and the pass's posts ours. The lock before a
/// player's pose goes in at the first pass: other parts still take the sum of X4's whole function behind this arm.
pub(crate) fn arm() {
    for counter in [&STARTS, &LATE, &DONE_BEFORE, &WAIT_NS, &WORK_NS, &HALF, &THREAD, &SCOPES] {
        counter.store(0, Relaxed);
    }
    OUT.store(false, Release);
    OVER.store(false, Release);
    posts::reset();
    questions::reset();
    let mode = asked();
    let refused = match mode {
        None => "value",
        Some(OFF) => "",
        Some(_) if !posts::arm() => "posts",
        Some(_) if !questions::arm() => "questions",
        Some(_) if !step_window::arm(User::Traffic, || (), join) => "entries",
        Some(_) => "",
    };
    if !refused.is_empty() {
        let _ = posts::restore();
        let _ = questions::restore();
    }
    REFUSED.set(refused);
    MODE.store(if refused.is_empty() { mode.unwrap_or(OFF) } else { OFF }, Release);
}

/// Asked for and refused: this client would play another simulation, so the session ends (`stations`).
pub(crate) fn refused() -> bool {
    !REFUSED.get().is_empty()
}

/// The place, the posts are ours, or nothing is armed (the tick check).
pub(crate) fn owned() -> bool {
    MODE.load(Relaxed) == OFF || (step_window::owned() && posts::owned() && questions::owned())
}

/// The gate's stop: a pass that is out is waited for, its events made; X4's code back. False: some of it is not.
pub(crate) fn restore() -> bool {
    let was = MODE.swap(OFF, AcqRel);
    finish();
    let place = was == OFF || step_window::restore(User::Traffic);
    let asked = questions::restore();
    posts::restore() && asked && place
}

/// C's `x4te_original_view` (determinism/physics/mass_traffic/early.h).
mod to_c {
    use core::ffi::c_uint;
    x4::c_api_function! {
        [] x4te original_view(rva: c_uint, copy: *mut u8, size: c_uint) =
            super::original(rva, x4::c::slice_mut(copy, size as usize))
    }
}

/// Our calls in these bytes of X4 read as X4's own.
fn original(rva: u32, copy: &mut [u8]) {
    posts::original_view(rva, copy);
    questions::original_view(rva, copy);
}

/// A pass is out: begun and not joined.
pub(super) fn out() -> bool {
    OUT.load(Acquire)
}

/// This is the thread of the pass that is out.
pub(super) fn works_for() -> bool {
    out() && ours(tls::x4_block())
}

/// `block` is the X4 block of the pass's thread.
fn ours(block: Address) -> bool {
    !block.is_null() && block.value() as u64 == THREAD.load(Relaxed)
}

/// An event of our own on the pass's thread (determinism/attention/traffic_tells), as X4's in the pass: `source` hears it at `due`.
pub(crate) fn says(source: Address, event: Address, due: f64) {
    posts::post(source.value(), event.value(), due);
}

/// This step's pass is due and not begun, in this half of a comparison (frame thread).
pub(crate) fn wanted() -> bool {
    MODE.load(Relaxed) != OFF && !out() && c_api::traffic_early_due() != 0 && ab::on(Change::TrafficEarly)
}

/// Behind the probe's step (frame thread, no scope open): the pass of this step begins, when it is due.
pub(super) fn behind_step() {
    begin(false);
}

/// The pass begun, when the end of this frame would begin one; `late`: at the join.
fn begin(late: bool) {
    let mode = MODE.load(Acquire);
    if mode == OFF || out() || !gate::on_frame_thread() || c_api::traffic_early_due() == 0 {
        return;
    }
    if !ab::on(Change::TrafficEarly) {
        HALF.fetch_add(u64::from(late), Relaxed);
        return;
    }
    let start = os::now_ns();
    if !early_player::take() {
        // A player's scope is open. At the last place that must not be: the next check stops the session.
        if late {
            REFUSED.set("scope");
        }
        return;
    }
    if !pose_guard::ensure() {
        REFUSED.set("poses");
        return;
    }
    THREAD.store(c_api::traffic_early_block().value() as u64, Relaxed);
    posts::begin();
    questions::begin();
    pose_guard::open(pose_guard::User::Traffic, true);
    OVER.store(false, Release);
    OUT.store(true, Release); // before the start: its first event is kept already
    if c_api::traffic_early_go() == 0 {
        OUT.store(false, Release);
        pose_guard::open(pose_guard::User::Traffic, false);
        return;
    }
    STARTS.fetch_add(1, Relaxed);
    LATE.fetch_add(u64::from(late), Relaxed);
    WORK_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    if mode == HERE {
        wait();
    }
}

/// The pass that is out, over after this (its events are made at the join). False: it was over already.
fn wait() -> bool {
    if !out() || OVER.load(Acquire) {
        return false;
    }
    let start = os::now_ns();
    DONE_BEFORE.fetch_add(u64::from(c_api::traffic_early_busy() == 0), Relaxed);
    if c_api::traffic_early_wait() == 0 {
        c_api::gate_finish(STOP_PASS);
    }
    OVER.store(true, Release);
    pose_guard::open(pose_guard::User::Traffic, false);
    WAIT_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    true
}

/// The pass that is out joined: waited for, its events made, the byte held.
fn finish() {
    wait();
    if OUT.swap(false, AcqRel) {
        let start = os::now_ns();
        posts::make();
        c_api::traffic_early_hold();
        WORK_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    }
}

/// Right before X4's job engine (frame slot 11), every step: a due pass that nobody began begins here.
fn join() {
    begin(true);
    finish();
}

/// Before a player's scope of the simulation opens (frame thread): it waits for the pass. A picture's does not.
pub(crate) fn before_scope() {
    if out() && gate::on_frame_thread() && wait() {
        SCOPES.fetch_add(1, Relaxed);
    }
}

/// The row's part.
pub(crate) fn fields(row: &mut Row<'_>) {
    let (mode, refused) = (MODE.load(Relaxed), REFUSED.get());
    if !refused.is_empty() {
        row.text("te_refused", refused);
    }
    if mode == OFF {
        return;
    }
    row.uint("te", mode);
    for (key, value) in [
        ("te_starts", &STARTS),
        ("te_late", &LATE),
        ("te_over", &DONE_BEFORE),
        ("te_wait_ns", &WAIT_NS),
        ("te_work_ns", &WORK_NS),
        ("te_half", &HALF),
        ("te_scopes", &SCOPES),
    ] {
        row.u64(key, value.load(Relaxed));
    }
    questions::fields(row);
    posts::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off, nothing begins, nothing is waited for and every place is X4's.
    #[test]
    fn off_changes_nothing() {
        behind_step();
        join();
        before_scope();
        assert!(!out() && !works_for() && !wait() && !refused() && owned());
        assert_eq!((STARTS.load(Relaxed), SCOPES.load(Relaxed)), (0, 0));
    }

    /// 1 and 2 may stand side by side, 0 with neither.
    #[test]
    fn the_switch_is_the_early_path_passes() {
        let parse = pipe_path::one_or_two;
        assert_eq!((parse(b"", 1), parse(b"1/2", 1), parse(b"1/2", 2)), (Some(OFF), Some(HERE), Some(2)));
        assert_eq!((parse(b"0/2", 1), parse(b"3", 1)), (None, None));
    }
}
