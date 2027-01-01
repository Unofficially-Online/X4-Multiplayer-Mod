//! X4MP_PATH_EARLY: the path pass of the next step runs beside this step's menus and picture. X4 releases the pass at the
//! head of a step and waits for it before anything moves; that wait is the largest single block of the frame thread that
//! no work of ours fills. Once the universe has moved (X4's frame slot 3) and the probe's step has run (the head of slot
//! 6: the players' commands carried out, the step's check read), nothing of the world changes until X4's job engine makes
//! ships (slot 11). So the next pass is released right behind the probe's step and joined right before slot 11; the head
//! of the next step finds its pass made and starts none.
//!   0 (unset)  off: every pass at the head of its step.
//!   1          the pass is released there and waited for at once: the same simulation as 2, nothing beside it.
//!   2          beside X4's menus and the picture's part of the step.
//!   3          as 2, and the radar's search beside X4's menus as well (`radar_beside`).
//!   1/2        client 1's and the others' value (a test of two; 1, 2 and 3 in any order).
//! 1, 2 and 3 are one simulation and another than 0 (a player's stick, the autopilot's start and stop and a new ship reach the
//! steering one step later), so every client of a session needs the same value or, for a test, 1, 2 and 3 side by side.
//! Where the probe's step did not run by itself (X4MP_PIPE_HUD 0, the first moves of a session), the pass runs whole
//! right before slot 11: a client may do that alone, the world is the same at both places.
//!
//! What the pass gets instead of what stands there:
//! - the time of the next step, worked out as X4's FrameTick will: game time + the step's length * the speed (`clock`).
//!   Its own pathing thread asks for a pass only when its clock has moved, so that clock is set back before the release;
//! - the next step's number for everything drawn at random or numbered in the pass (`tick`);
//! - the view bank written last (`view`): X4 shows it to helpers only from the next step on;
//! - what X4 answered for player 1's ship before the release (`early_player`): the picture puts another player's words in
//!   that place.
//!
//! The radar's search goes out with the pass, as at the head of a step, with the same time, number and view bank, and is
//! waited for before the frame goes on, with 2 as with 1 (pe_radar_ns). That bank is the one the display layers put drawn
//! places into, and `drawn` gives X4's back to the path helpers only: beside the picture the search could measure to a
//! drawn ship. MEASURED while it still ran there, 1 and 2 side by side: one station's radar noticed a change some steps
//! later on one client, every ship equal (which contact it was, no row of that game says).
//! With 3 that wait stands right before the picture (slot 10, `picture_begins`); what the search reads beside the menus is
//! in radar_beside.rs. Whatever makes the frame thread wait for the pass waits for the search, too.
//!
//! So beside the picture run the pathing thread and its helpers, nothing else. Open till the join, without a thread of
//! their own: the parked zone slot (requests of the pathing threads only), the radar's copies for the avoidance lookup,
//! the radar's sectors in our order (read by the next search only), X4's command queue. The route calculator works right
//! before the release and behind the join, when the drawn places are out of the bank again (slot 10's end).
//!
//! Kept as beside the scripts (mod.rs): the pass's posts and commands and the frame thread's orders go to X4 at the
//! join, and X4's command queue is not emptied in between; an object that changes its parent, its pose or its agent
//! meanwhile waits for the pass, and so does a player's scope of the simulation (writers.rs).
//! Not started, counted by reason: no session step, X4 has not swapped the pathing banks, the game stands still or its
//! speed fell (a pass never goes back in time), the pathing thread not seen yet, the off half of a comparison
//! (X4MP_AB_OF=path_early), the step whose end is saved for a joiner (it makes the next pass itself). The pass is then
//! released at the head of its step as always.
//!
//! PATH_PARALLEL row: pe= the mode; pe_steps passes released early; pe_beside of those, still at work at the join;
//! pe_run_ns release to end; pe_wait_ns the wait in the join; pe_work_ns the frame thread's own work at both places;
//! pe_skipped by reason (step/swap/time/thread/half/queue); pe_late steps whose pass ran whole before slot 11;
//! pe_wrong_time steps whose head found another time than the pass got; pe_stamps times the stamps' walk was given the
//! pass's time; pe_scopes the players' scopes opened while it was
//! out: pe_scope_steps the steps with one, pe_scope_after_ns from the release to the first of a step, pe_scope_left_ns
//! what the pass still had to do then (the price of a wait there; only the simulation's scopes wait); pe_radar_ns the
//! wait for the radar's search behind the release (3: before the picture); pe_radar_open the steps in which that wait
//! was longer than 20 us; pr_ the search's questions beside the menus (radar_beside.rs).
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{frame_tick, pathing_manager, thread_state, timer, timer_base};
use x4::{Address, Row, gate, image, os, tls};

use super::super::ab::{self, Change};
use super::super::step_window::{self, User};
use super::super::{pipe_events, pose_guard, switches};
use super::{drawn, early_player, radar_beside};
use crate::determinism::navigation::path_determinism::client_slot;
use crate::determinism::navigation::path_parallel::{c_api, leavers_alone};

/// Off.
const OFF: u32 = 0;
/// Released early, waited for at once.
const HERE: u32 = 1;
/// Released early, joined before the job engine.
#[cfg(test)]
const BESIDE: u32 = 2;
/// And the radar's search beside the menus.
const RADAR_BESIDE: u32 = 3;
/// A wait for the radar's search from which on it counts as still at work, ns.
const RADAR_OPEN_NS: u64 = 20_000;
/// The view word of a pass that runs early: like the frame thread's (not 0) X4 reads the bank written last, and unlike
/// it (not 1) our own modules still know a helper by it.
const VIEW_LATEST: u32 = 2;
/// The smallest step of the clock X4's pathing thread makes a pass for.
const LEAST_STEP: f64 = 0.0001;
/// The pathing manager is running (its thread's state).
const RUNNING: i32 = 2;
/// The manager's thread state.
const THREAD_STATE: usize = 0x84;
/// Its 'the banks are swapped' byte.
const SWAPPED: usize = 0x88;
/// Reasons a step starts no early pass.
const REASONS: usize = 6;

/// This session's value.
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// An early pass is out: from before its release to the end of its join.
static OUT: AtomicBool = AtomicBool::new(false);
/// The next head of a step finds its pass made.
static MADE: AtomicBool = AtomicBool::new(false);
/// The world of this step has moved and the next pass is not asked for yet.
static WANTED: AtomicBool = AtomicBool::new(false);
/// The game time the early pass gets, and the last pass's (bits).
static TIME: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// X4's thread block of the pathing thread, once a pass has run on it.
static THREAD: AtomicU64 = AtomicU64::new(0);
/// When the pass was released, ns.
static RELEASED_NS: AtomicU64 = AtomicU64::new(0);

/// Passes released early.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Of those, still at work at the join.
static BESIDE_JOIN: AtomicU64 = AtomicU64::new(0);
/// From the release to the pass's end, ns.
static RUN_NS: AtomicU64 = AtomicU64::new(0);
/// The wait in the join, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// The frame thread's own work at both places, ns.
static WORK_NS: AtomicU64 = AtomicU64::new(0);
/// The wait for the radar's search behind the release, ns.
static RADAR_NS: AtomicU64 = AtomicU64::new(0);
/// Steps that found it still at work before the picture (3).
static RADAR_OPEN: AtomicU64 = AtomicU64::new(0);
/// The radar's search went out with the pass and is not waited for yet (3).
static RADAR_DUE: AtomicBool = AtomicBool::new(false);
/// Steps without one, by reason.
static SKIPPED: [AtomicU64; REASONS] = [const { AtomicU64::new(0) }; REASONS];
/// Steps whose head found another time than their pass got.
static WRONG_TIME: AtomicU64 = AtomicU64::new(0);
/// Times the stamps' walk was given an early pass's time.
static STAMPS_AHEAD: AtomicU64 = AtomicU64::new(0);
/// Steps whose pass ran whole right before the job engine.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Players' scopes opened while an early pass was out.
static SCOPES: AtomicU64 = AtomicU64::new(0);
/// The first one of this step, ns (0: none yet).
static FIRST_SCOPE_NS: AtomicU64 = AtomicU64::new(0);
/// Steps that had one; ns from the release to it; ns the pass went on behind it.
static FIRST_SCOPE: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Why a step starts no early pass; the number is its place in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skip {
    /// No admitted step of a session.
    Step = 0,
    /// The pathing thread does not run, or the banks are not swapped.
    Swap = 1,
    /// The clock stands or would go back.
    Time = 2,
    /// The pathing thread has not been seen yet.
    Thread = 3,
    /// The off half of a comparison.
    Half = 4,
    /// The emptying of X4's command queue is not ours to hold.
    Queue = 5,
}

/// A switch of two forms of one simulation: '0', '1' or '2' for all clients, or '1' and '2' by client, a slash between
/// them (client `slot`'s; the last for the rest); None: refused.
pub(crate) fn parse(text: &[u8], slot: u32) -> Option<u32> {
    parse_to(text, slot, 2)
}

/// The same with the forms 1 to `last_form`.
fn parse_to(text: &[u8], slot: u32, last_form: u32) -> Option<u32> {
    let one = |word: &[u8]| match *word {
        [n @ b'1'..=b'9'] => Some(u32::from(n - b'0')).filter(|form| *form <= last_form),
        _ => None,
    };
    let words = || text.split(|c| *c == b'/');
    let last = words().count() - 1;
    match text {
        [] | [b'0'] => Some(OFF),
        _ if last != 0 && (slot == 0 || words().any(|word| one(word).is_none())) => None,
        _ => words().nth((slot.max(1) as usize - 1).min(last)).and_then(one),
    }
}

/// The value asked for (None: not one of its values).
pub(super) fn asked() -> Option<u32> {
    let mut text = [0; 16];
    let length = switches::setting(c"X4MP_PATH_EARLY", &mut text) as usize;
    parse_to(text.get(..length)?, client_slot(), RADAR_BESIDE)
}

/// The switch names it in this session, armed yet or not.
pub(crate) fn asks() -> bool {
    asked() != Some(OFF)
}

/// The radar's search is to go on beside the menus in this session, armed yet or not.
pub(crate) fn asks_for_radar_beside() -> bool {
    asked() == Some(RADAR_BESIDE)
}

/// Every counter 0, nothing out (the arm).
pub(super) fn reset() {
    let counters = [
        &STEPS,
        &BESIDE_JOIN,
        &RUN_NS,
        &WAIT_NS,
        &WORK_NS,
        &RADAR_NS,
        &RADAR_OPEN,
        &WRONG_TIME,
        &STAMPS_AHEAD,
        &LATE,
        &SCOPES,
        &THREAD,
    ];
    for counter in counters.into_iter().chain(&SKIPPED).chain(&TIME).chain(&FIRST_SCOPE) {
        counter.store(0, Relaxed);
    }
    OUT.store(false, Release);
    MADE.store(false, Release);
    WANTED.store(false, Relaxed);
    RADAR_DUE.store(false, Release);
    drawn::reset();
}

/// The pass's threads and the drawing may both ask a player's ship for its pose now (or no longer): X4's map of poses
/// has no lock of its own.
fn shares_poses(on: bool) {
    pose_guard::open(pose_guard::User::Paths, on);
}

/// At the arm of the station (nothing admitted yet): the two places of a step ours, the questions for player 1's ship
/// ours. The lock before a player's pose goes in at the first release: pilot_stock and path_determinism still take the
/// sum of X4's whole function behind this arm. False: refused, X4's entries are its own again.
pub(super) fn arm(mode: u32) -> bool {
    let done = early_player::arm()
        && (mode != RADAR_BESIDE || radar_beside::arm())
        && step_window::arm(User::Paths, behind_world, before_jobs);
    if !done {
        let _ = early_player::restore();
        let _ = radar_beside::restore();
    }
    MODE.store(if done { mode } else { OFF }, Release);
    done
}

/// Both places given back (nothing out any more).
pub(super) fn restore() -> bool {
    MADE.store(false, Release);
    WANTED.store(false, Relaxed);
    if MODE.swap(OFF, Relaxed) == OFF {
        return true;
    }
    let own = early_player::restore();
    let own = radar_beside::restore() && own;
    step_window::restore(User::Paths) && own
}

/// Both places and the questions are ours, or nothing is armed (the tick check).
pub(super) fn owned() -> bool {
    MODE.load(Relaxed) == OFF || (step_window::owned() && early_player::owned() && radar_beside::owned())
}

/// The switch is on in this session.
pub(super) fn armed() -> bool {
    MODE.load(Relaxed) != OFF
}

/// An early pass is out.
pub(crate) fn out() -> bool {
    OUT.load(Acquire)
}

/// The radar's search is out and goes on beside the menus.
pub(super) fn radar_beside() -> bool {
    MODE.load(Relaxed) == RADAR_BESIDE && out()
}

/// This thread works for the early pass that is out: X4's pathing thread, or a helper that carries the pass's mark.
pub(super) fn works_for() -> bool {
    let block = tls::x4_block();
    out()
        && !block.is_null()
        && (block.value() as u64 == THREAD.load(Relaxed)
            || block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>() == VIEW_LATEST)
}

/// The number of the step whose pass is out or runs: the next step's for an early one.
pub(crate) fn tick() -> u64 {
    gate::tick() + u64::from(out())
}

/// The view word for a helper of the pass that runs (0: X4's own, the published bank).
pub(crate) fn view() -> u32 {
    if out() { VIEW_LATEST } else { 0 }
}

/// The view word into `block`, the X4 block of a thread that works for the pass (nothing while the switch is off).
pub(crate) fn view_into(block: Address) {
    if MODE.load(Relaxed) != OFF && !block.is_null() {
        block.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(view());
    }
}

/// The thread's view word `view` is a helper's (not the frame thread's, not a pathing thread's own).
pub(crate) fn helper(view: Option<u32>) -> bool {
    matches!(view, Some(0 | VIEW_LATEST))
}

/// The game time for a thread that works for this pass and whose clock says `before`: X4's own `now`, or the next step's
/// for an early pass. Never back behind `before` while the switch is on (the speed may have fallen since).
pub(crate) fn clock(now: f64, before: f64) -> f64 {
    if MODE.load(Relaxed) == OFF {
        return now;
    }
    let of_pass = if out() { f64::from_bits(TIME[0].load(Relaxed)) } else { now };
    of_pass.max(before)
}

/// X4's sync of a thread's clock with the game's, for the walk over the paths' stamps behind the join (frame thread).
/// While the switch is on it is `sync_with_pass`; off it is X4's own function.
pub(crate) fn sync_fn() -> extern "C" fn() {
    if MODE.load(Relaxed) == OFF { x4_sync() } else { sync_with_pass }
}

/// X4's SyncThreadGameTime in the running image.
fn x4_sync() -> extern "C" fn() {
    timer::function::SYNC_THREAD_GAME_TIME.as_c_fn::<extern "C" fn()>()
}

/// X4's sync, then the early pass's own time: X4's clock still shows the step that ends, and the stamps' walk refuses a
/// time that is not later than its thread's.
extern "C" fn sync_with_pass() {
    x4_sync()();
    let ahead = clock_into(tls::x4_block(), out().then(|| TIME[0].load(Relaxed)));
    STAMPS_AHEAD.fetch_add(u64::from(ahead), Relaxed);
}

/// The time (its bits) of the early pass that is out into `block`, the X4 block of a thread that works behind its join;
/// false, and the block as it was, while none is out.
fn clock_into(block: Address, of_pass: Option<u64>) -> bool {
    let Some(bits) = of_pass.filter(|_| !block.is_null()) else {
        return false;
    };
    block.offset(thread_state::GAME_TIME).store_plain::<u64>(bits);
    true
}

/// The next step's game time, from X4's clock as FrameTick will move it.
fn next_time() -> f64 {
    let now = image::load_value::<f64>(&timer::global::GAME_TIME);
    let step = image::load_value::<f64>(&frame_tick::global::MOVIE_CAPTURE_FRAME_TIME);
    let speed = image::load_value::<f64>(&timer_base::global::SPEED);
    now + step * speed
}

/// Whether the step may start one: in this order, so that every client counts the same reason.
fn ready(step: bool, half: bool, swapped: bool, thread: bool, forward: bool) -> Result<(), Skip> {
    match (step, half, swapped, thread, forward) {
        (false, ..) => Err(Skip::Step),
        (_, false, ..) => Err(Skip::Half),
        (_, _, false, ..) => Err(Skip::Swap),
        (_, _, _, false, _) => Err(Skip::Thread),
        (.., false) => Err(Skip::Time),
        _ => Ok(()),
    }
}

/// Behind X4's slot 3 (frame thread): the world of the step has moved.
fn behind_world() {
    WANTED.store(MODE.load(Relaxed) != OFF, Relaxed);
}

/// The next step's pass is still to be released in this step, in this half of a comparison (frame thread).
pub(crate) fn wanted() -> bool {
    WANTED.load(Relaxed) && ab::on(Change::PathEarly)
}

/// Behind the probe's step, ahead of X4's own menus (MoveWorker, outside the UI's scope): the next step's pass released.
pub(crate) fn behind_step() {
    if WANTED.load(Relaxed) {
        release();
    }
}

/// The next step's pass released, once a step. While a player's scope is open it is still wanted afterwards.
fn release() {
    let mode = MODE.load(Acquire);
    if mode == OFF || out() || !early_player::take() {
        return;
    }
    WANTED.store(false, Relaxed);
    let start = os::now_ns();
    let step =
        gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread() && c_api::path_early_step() != 0;
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    let swapped = step
        && !manager.is_null()
        && manager.offset(THREAD_STATE).load_plain::<i32>() == RUNNING
        && manager.offset(SWAPPED).load_plain::<u8>() == 1;
    let thread = Address::new(THREAD.load(Relaxed) as usize);
    let next = next_time();
    let last =
        if thread.is_null() { next } else { thread.offset(thread_state::GAME_TIME).load_plain::<f64>() };
    let forward = next.is_finite() && next - last >= LEAST_STEP;
    if let Err(why) = ready(step, ab::on(Change::PathEarly), swapped, !thread.is_null(), forward) {
        SKIPPED[why as usize].fetch_add(1, Relaxed);
        return;
    }
    if !pose_guard::ensure() {
        super::REFUSED.set("early_poses"); // no pass beside the drawing without it: the next check stops the session
        return;
    }
    // X4's command queue is emptied here and then again behind the join: what the pass and the menus put in stays.
    if !pipe_events::pass_out(true) {
        SKIPPED[Skip::Queue as usize].fetch_add(1, Relaxed);
        return;
    }
    TIME[0].store(next.to_bits(), Relaxed);
    TIME[1].store(last.to_bits(), Relaxed);
    OUT.store(true, Release);
    drawn::pass_out(true);
    shares_poses(true);
    if c_api::path_early_go(manager) == 0 {
        shares_poses(false);
        let _ = pipe_events::pass_out(false);
        return; // the gate stopped, nothing runs
    }
    STEPS.fetch_add(1, Relaxed);
    let sent = os::now_ns();
    WORK_NS.fetch_add(sent.saturating_sub(start), Relaxed);
    RADAR_DUE.store(true, Release);
    if mode != RADAR_BESIDE {
        radar_home();
    }
    if mode == HERE {
        join();
    }
}

/// The radar's search that is out waited for (the frame thread, or one that waits for the pass in its place; two may wait
/// side by side).
pub(super) fn radar_home() {
    if !RADAR_DUE.load(Acquire) {
        return;
    }
    let start = os::now_ns();
    let _ = c_api::path_early_radar(); // (0: the gate stopped, `join` finds nothing out)
    leavers_alone::go(); // no script runs beside this pass: the ships that leave a dock waited for the radar alone
    let ns = os::now_ns().saturating_sub(start);
    if RADAR_DUE.swap(false, Release) {
        RADAR_NS.fetch_add(ns, Relaxed);
        RADAR_OPEN.fetch_add(u64::from(ns > RADAR_OPEN_NS), Relaxed);
    }
}

/// X4's picture is about to be made (slot 10, the frame thread): the radar's search is home before it.
pub(crate) fn picture_begins() {
    radar_home();
}

/// Right before the release (the gate's work for the pass is done). X4's pathing thread compares its clock with the
/// game's: set an hour back, it makes a pass whatever the time is; `begins` then sets both words right on that thread.
pub(super) fn before_release() {
    let thread = Address::new(THREAD.load(Relaxed) as usize);
    let next = f64::from_bits(TIME[0].load(Relaxed));
    thread.offset(thread_state::GAME_TIME).store_plain::<f64>(next - 3600.0);
    FIRST_SCOPE_NS.store(0, Relaxed);
    RELEASED_NS.store(os::now_ns(), Relaxed);
}

/// Right before X4's job engine (frame thread): the early pass joined; one that was not released yet runs whole here.
fn before_jobs() {
    if WANTED.load(Relaxed) {
        let made = STEPS.load(Relaxed);
        release();
        LATE.fetch_add(STEPS.load(Relaxed).wrapping_sub(made), Relaxed);
        if WANTED.swap(false, Relaxed) {
            // A player's scope open at the last place: the next check stops the session.
            super::REFUSED.set("early_scope");
        }
    }
    join();
}

/// The early pass that is out waited for, and its work after the join done (frame thread, a fixed place of the step).
fn join() {
    if !out() || !gate::on_frame_thread() || !super::early_claimed() {
        return;
    }
    radar_home();
    let start = os::now_ns();
    let ended = super::END_NS.load(Acquire);
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    let waited = c_api::path_early_end(manager);
    OUT.store(false, Release);
    drawn::pass_out(false);
    shares_poses(false);
    MADE.store(waited != 0, Release);
    let _ = pipe_events::pass_out(false);
    let end = os::now_ns();
    let over = super::END_NS.load(Acquire);
    let released = RELEASED_NS.load(Relaxed);
    RUN_NS.fetch_add(over.saturating_sub(released), Relaxed);
    let scope = FIRST_SCOPE_NS.load(Relaxed);
    if scope != 0 {
        let of_step = [1, scope.saturating_sub(released), over.saturating_sub(scope)];
        FIRST_SCOPE.iter().zip(of_step).for_each(|(sum, n)| _ = sum.fetch_add(n, Relaxed));
    }
    BESIDE_JOIN.fetch_add(u64::from(ended == 0), Relaxed);
    let wait = if ended == 0 { over.saturating_sub(start) } else { 0 };
    WAIT_NS.fetch_add(wait, Relaxed);
    WORK_NS.fetch_add(end.saturating_sub(start).saturating_sub(wait), Relaxed);
}

/// path_release at the head of a step: its pass was made at the end of the last one. Asked once a step.
pub(crate) fn taken() -> bool {
    if MODE.load(Relaxed) == OFF {
        return false;
    }
    WANTED.store(false, Relaxed);
    join(); // the job engine's slot did not run
    let made = MADE.swap(false, Relaxed);
    if made {
        let now = image::load_value::<f64>(&timer::global::GAME_TIME);
        WRONG_TIME.fetch_add(u64::from(now.to_bits() != TIME[0].load(Relaxed)), Relaxed);
    }
    made
}

/// The gate stops: nothing is out any more (a pass that ran was joined).
pub(super) fn stopped() {
    RADAR_DUE.store(false, Release);
    if OUT.swap(false, Release) {
        drawn::pass_out(false);
        shares_poses(false);
        if gate::on_frame_thread() {
            let _ = pipe_events::pass_out(false);
        }
    }
}

/// The pass begins, on X4's pathing thread: its clock, the manager's time and the pass's length as X4's loop would have
/// set them at the next step's head. False: X4's clock is behind the last pass (its speed fell), so none runs, and the
/// thread keeps the last pass's time: the next one goes on from there.
pub(crate) fn begins(manager: Address) -> bool {
    if MODE.load(Relaxed) == OFF {
        return true;
    }
    let block = tls::x4_block();
    THREAD.store(block.value() as u64, Relaxed);
    if out() {
        let [now, last] = [0, 1].map(|n| f64::from_bits(TIME[n].load(Relaxed)));
        block.offset(thread_state::GAME_TIME).store_plain::<f64>(now);
        block.offset(thread_state::PREVIOUS_TIME).store_plain::<f64>(last);
        manager.offset(pathing_manager::PASS_TIME).store_plain::<f64>(now);
        manager.offset(pathing_manager::PASS_DT).store_plain::<f32>((now - last) as f32);
    }
    let forward = manager.offset(pathing_manager::PASS_DT).load_plain::<f32>() > 0.0;
    if !forward {
        let last = block.offset(thread_state::PREVIOUS_TIME).load_plain::<f64>();
        block.offset(thread_state::GAME_TIME).store_plain::<f64>(last);
    }
    forward
}

/// A player's scope opens (any thread): counted while an early pass is out.
pub(super) fn scope() {
    if out() {
        SCOPES.fetch_add(1, Relaxed);
        let _ = FIRST_SCOPE_NS.compare_exchange(0, os::now_ns(), Relaxed, Relaxed);
    }
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == OFF {
        return;
    }
    row.uint("pe", mode);
    for (key, value) in [
        ("pe_steps", &STEPS),
        ("pe_beside", &BESIDE_JOIN),
        ("pe_run_ns", &RUN_NS),
        ("pe_wait_ns", &WAIT_NS),
        ("pe_work_ns", &WORK_NS),
        ("pe_radar_ns", &RADAR_NS),
        ("pe_radar_open", &RADAR_OPEN),
        ("pe_wrong_time", &WRONG_TIME),
        ("pe_stamps", &STAMPS_AHEAD),
        ("pe_late", &LATE),
        ("pe_scopes", &SCOPES),
        ("pe_scope_steps", &FIRST_SCOPE[0]),
        ("pe_scope_after_ns", &FIRST_SCOPE[1]),
        ("pe_scope_left_ns", &FIRST_SCOPE[2]),
    ] {
        row.u64(key, value.load(Relaxed));
    }
    row.key("pe_skipped");
    for (n, value) in SKIPPED.iter().enumerate() {
        if n != 0 {
            row.append_text("/");
        }
        row.append_u64(value.load(Relaxed));
    }
    step_window::fields(row);
    early_player::fields(row);
    drawn::fields(row);
    if mode == RADAR_BESIDE {
        radar_beside::fields(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is off; one digit up to 2, or 1 and 2 by client; anything else is refused: with 0 it is another simulation.
    #[test]
    fn the_switch_takes_a_digit_or_one_for_each_client() {
        assert_eq!((parse(b"", 0), parse(b"0", 0), parse(b"1", 0)), (Some(OFF), Some(OFF), Some(HERE)));
        assert_eq!((parse(b"2", 3), parse(b"3", 1), parse(b"12", 1)), (Some(BESIDE), None, None));
        let both = [1, 2, 3].map(|slot| parse(b"1/2", slot));
        assert_eq!(both, [Some(HERE), Some(BESIDE), Some(BESIDE)]);
        assert_eq!((parse(b"1/2", 0), parse(b"0/2", 2), parse(b"1/", 1)), (None, None, None));
        let paths = |text, slot| parse_to(text, slot, RADAR_BESIDE);
        assert_eq!((paths(b"3", 1), paths(b"1/3", 2), paths(b"3/2", 1)), (Some(3), Some(3), Some(3)));
        assert_eq!((paths(b"4", 1), paths(b"0/3", 1), paths(b"0", 1)), (None, None, Some(OFF)));
    }

    /// The first reason in the fixed order counts, and only a step that has them all starts a pass.
    #[test]
    fn a_step_starts_one_only_with_everything_there() {
        assert_eq!(ready(true, true, true, true, true), Ok(()));
        assert_eq!(ready(false, false, false, false, false), Err(Skip::Step));
        assert_eq!(ready(true, false, false, false, false), Err(Skip::Half));
        assert_eq!(ready(true, true, false, false, false), Err(Skip::Swap));
        assert_eq!(ready(true, true, true, false, false), Err(Skip::Thread));
        assert_eq!(ready(true, true, true, true, false), Err(Skip::Time));
    }

    /// A helper's view word is X4's 0 or an early pass's; the frame thread's 1 and no block are not.
    #[test]
    fn a_helper_is_known_by_its_view_word() {
        assert!(helper(Some(0)) && helper(Some(VIEW_LATEST)));
        assert!(!helper(Some(1)) && !helper(None));
    }

    /// The stamps' walk behind an early pass gets that pass's time, not the one X4's clock still shows; without one its
    /// thread's clock stays as X4 set it.
    #[test]
    fn the_stamps_get_the_time_of_the_pass_that_is_out() {
        let mut words = [0u64; thread_state::GAME_TIME / 8 + 1];
        let block = Address::new(words.as_mut_ptr() as usize);
        let clock = || block.offset(thread_state::GAME_TIME).load_plain::<f64>();
        let (ends, next) = (134.0f64, 134.05f64);
        block.offset(thread_state::GAME_TIME).store_plain::<f64>(ends);
        assert!(!clock_into(block, None) && clock() == ends);
        assert!(clock_into(block, Some(next.to_bits())) && clock() == next);
        assert!(!clock_into(Address::NULL, Some(next.to_bits())));
    }

    /// Off, the clock and the step's number are X4's and the gate's own.
    #[test]
    fn off_changes_nothing() {
        assert_eq!((clock(2.0, 3.0), view(), out()), (2.0, 0, false));
        assert!(!taken());
    }
}
