//! X4's AI script run in the wait for the pathing pass (X4MP_V3_SCRIPTS): the frame thread waits there for helpers, and
//! the scripts are its largest piece of work that needs nothing but itself. All scripts stay on X4's own thread, one
//! after the other, in X4's order: only their place in the step changes. X4 itself lets them run beside the pass.
//!   0 (unset)  off: X4's place, late in the frame update.
//!   1          the new place, the pass waited for first: nothing runs beside anything; and compared (compare.rs):
//!              what the scripts changed that the pass reads. Slow, a proof and no way to play.
//!   2          the new place, beside the pass. The same simulation as 1. X4MP_AB with X4MP_AB_OF=v3_scripts makes
//!              its off halves wait like 1, also staggered between clients: the test of "the same".
//!   3          as 2, but the off halves are X4's place. That is another simulation: one player alone, for the time.
//! 0 AND 1 ARE NOT THE SAME GAME: the scripts of step N - 1 run at the start of step N, with that step's game time,
//! and the pass takes a ship's new order one step later. Every client of a session needs 0, or every client 1 or 2.
//!
//! The machinery is perf/pipe_path's (its mode 4): the pass's own commands and posts are kept and applied at the join,
//! which comes right after the scripts; what a script changes and the pass reads waits for the pass (writers.rs).
//! X4's own call, which the boot hold has already, is left out once in a step whose scripts ran here.
//! Rows: v3s the switch, v3s_early runs in the new place, v3s_serial those with the pass waited for, v3s_ns their time
//! (waits inside them too), v3s_left_out X4's calls left out, v3s_in_place X4's calls that ran while the switch is on
//! (the off halves of 3, a pass that laid out nothing); v3s_time the game time's bits and v3s_wakes the queued wakes of
//! the last run here, equal on every client in a row of the same step, a joiner's too. The overlap is pipe_beside and
//! pipe_beside_ns, the waits by cause pipe_wait_by. X4MP_SCRIPT_TIMES=1 (times.rs): what the searching actions cost.
mod compare;
pub(crate) mod radar;
mod radar_posts;
pub(super) mod scope_test;
mod times;
pub(super) mod words;

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Row, gate, os, tls};

use super::ab::{self, Change};
use super::{sector_owner, switches};
use crate::session::boot_hold;

/// Off.
const OFF: u32 = 0;
/// The new place, after the pass.
const SERIAL: u32 = 1;
/// The new place, beside the pass.
const BESIDE: u32 = 2;
/// Beside the pass in turns with X4's place.
const TURNS: u32 = 3;

/// This session's value (the arm).
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// This step's place (frame thread), as `Place`.
static PLACE: AtomicU32 = AtomicU32::new(Place::Own as u32);
/// The step whose scripts ran here and whose own call is still to come; 0 none.
static RAN: AtomicU64 = AtomicU64::new(0);
/// Runs in the new place.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// Of those, with the pass waited for first.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Their time, ns.
static NS: AtomicU64 = AtomicU64::new(0);
/// The game time's bits of the last run in the new place.
static TIME: AtomicU64 = AtomicU64::new(0);
/// The wakes that run found queued.
static WAKES: AtomicU64 = AtomicU64::new(0);
/// X4's calls left out.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// X4's calls that ran.
static IN_PLACE: AtomicU64 = AtomicU64::new(0);

/// Where a step's scripts run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Place {
    /// X4's.
    Own = 0,
    /// At the release, the pass over.
    After = 1,
    /// At the release, beside the pass.
    Beside = 2,
}

/// The place for a switch value, `live` in a comparison's on half (always without one).
fn place(mode: u32, live: bool) -> Place {
    match (mode, live) {
        (SERIAL, _) | (BESIDE, false) => Place::After,
        (BESIDE | TURNS, true) => Place::Beside,
        _ => Place::Own,
    }
}

/// The switch: '0'..='3'; anything else is refused.
fn parse(length: u32, first: u8) -> Option<u32> {
    match (length, first) {
        (0, _) => Some(OFF),
        (1, b'0'..=b'3') => Some(u32::from(first - b'0')),
        _ => None,
    }
}

/// The switch's value; None: a wrong one.
fn setting() -> Option<u32> {
    let mut value = [0; 4];
    let length = switches::setting(c"X4MP_V3_SCRIPTS", &mut value);
    parse(length, value[0])
}

/// The switch asks for the new place (pipe_path's arm); None: a wrong value.
pub(super) fn asked() -> Option<bool> {
    setting().map(|mode| mode != OFF)
}

/// pipe_path's arm: its machinery is there for us (`ours`), or we stay off.
pub(super) fn arm(ours: bool) {
    for counter in [&EARLY, &WAITED, &NS, &TIME, &WAKES, &LEFT_OUT, &IN_PLACE, &RAN] {
        counter.store(0, Relaxed);
    }
    PLACE.store(Place::Own as u32, Relaxed);
    MODE.store(if ours { setting().unwrap_or(OFF) } else { OFF }, Relaxed);
    times::arm();
    scope_test::arm(ours);
    words::arm();
}

/// pipe_path's arm, before ours: the scripts beside the radar too (X4MP_V4_RADAR). "" or why it refuses.
pub(super) fn arm_radar(ours: bool) -> &'static str {
    radar::arm(ours && setting() == Some(BESIDE))
}

/// The radar's copies are installed. "" or why the scripts cannot run beside the radar.
pub(super) fn radar_copies() -> &'static str {
    radar::copies_installed()
}

/// X4MP_V4_RADAR is on and the radar's copies never came.
pub(super) fn radar_missing() -> bool {
    radar::missing()
}

/// This step's pass is laid out and its radar still to be joined: true when that comes behind the scripts.
pub(super) fn radar_late() -> bool {
    let now = PLACE.load(Relaxed);
    radar::begin(now != Place::Own as u32, now == Place::Beside as u32)
}

/// path_release's join of the radar is made (any step of a session).
pub(crate) fn radar_joined() {
    radar::joined();
}

/// The hooks of the scripts beside the radar are ours, or there are none (the tick check).
pub(super) fn owned() -> bool {
    radar::owned()
}

/// pipe_path's restore (the stop). False: X4 has not got everything back.
pub(super) fn restore() -> bool {
    let radar = radar::restore();
    times::restore() && radar
}

/// Before the release of a step's pass (frame thread): whether its scripts run there. The step's number and the switch
/// decide, the same on every client from its first step on (a joiner's too); no clock does.
pub(super) fn step_begin() -> bool {
    let ready = gate::active() && gate::tick() != 0 && boot_hold::installed();
    let now = if ready { place(MODE.load(Relaxed), ab::on(Change::V3Scripts)) } else { Place::Own };
    PLACE.store(now as u32, Relaxed);
    if now != Place::Own {
        words::release();
    }
    now != Place::Own
}

/// A gated step without the boot hold's hook: X4's call could not be left out, so the scripts cannot run here.
pub(super) fn no_place() -> bool {
    placeless(gate::active(), gate::tick(), boot_hold::installed())
}

/// `no_place` for a gate that is `active`, its step `tick`, the hook `installed`.
fn placeless(active: bool, tick: u64, installed: bool) -> bool {
    active && tick != 0 && !installed
}

/// The switch is 1: what the scripts change is compared with what the pass read.
pub(super) fn compares() -> bool {
    MODE.load(Relaxed) == SERIAL
}

/// The pass has a ship that leaves a dock (path_parallel's `leavers_alone`): this step's scripts come behind the pass, its
/// radar before them. The simulation is the same in both places. Nothing for a step whose scripts stay in X4's.
pub(super) fn keep_back() {
    if PLACE.load(Relaxed) == Place::Beside as u32 {
        PLACE.store(Place::After as u32, Relaxed);
    }
}

/// This step's pass is waited for before the scripts.
pub(super) fn after_the_pass() -> bool {
    PLACE.load(Relaxed) == Place::After as u32
}

/// The scripts, at the release (frame thread; the thread's game time is still the previous step's, as it was where X4
/// would have run them).
pub(super) fn run() {
    if compares() {
        compare::before();
    }
    let start = os::now_ns();
    RAN.store(gate::tick(), Relaxed);
    let block = tls::x4_block();
    if !block.is_null() {
        TIME.store(block.offset(thread_state::GAME_TIME).load_plain(), Relaxed);
    }
    scope_test::run();
    if sector_owner::requested() {
        // Its place is X4's own, one step earlier: what an event, a turn or a hand-over has woken since is held here.
        sector_owner::clock::count(sector_owner::clock::Part::Hold, sector_owner::hold::before_scripts);
    }
    let before = words::before();
    WAKES.store(boot_hold::run_scripts(), Relaxed);
    words::after(&before);
    EARLY.fetch_add(1, Relaxed);
    WAITED.fetch_add(u64::from(after_the_pass()), Relaxed);
    radar::end();
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    if compares() {
        compare::after();
    }
}

/// The step `ran` is this one; asked once, so that a gate that has stopped leaves out one call at most.
fn take(ran: &AtomicU64, tick: u64) -> bool {
    ran.swap(0, Relaxed) == tick && tick != 0
}

/// X4's own call in the frame update (the boot hold's hook): true when this step's scripts have run.
pub(crate) fn leave_out() -> bool {
    if MODE.load(Relaxed) == OFF {
        return false;
    }
    let out = take(&RAN, gate::tick());
    (if out { &LEFT_OUT } else { &IN_PLACE }).fetch_add(1, Relaxed);
    out
}

/// The comparison's lists (1 only), and the searching actions' times.
pub(crate) fn compared(row: &mut Row<'_>) {
    times::status(row);
    if compares() {
        compare::status(row);
    }
}

/// The counters, behind pipe_path's in its two rows (nothing while the switch is unset).
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == OFF {
        return;
    }
    row.uint("v3s", mode);
    words::fields(row);
    scope_test::fields(row);
    for (key, value) in [
        ("v3s_early", &EARLY),
        ("v3s_serial", &WAITED),
        ("v3s_ns", &NS),
        ("v3s_time", &TIME),
        ("v3s_wakes", &WAKES),
        ("v3s_left_out", &LEFT_OUT),
        ("v3s_in_place", &IN_PLACE),
    ] {
        row.u64(key, value.load(Relaxed));
    }
    radar::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is off; one digit up to 3; anything else is refused.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!((parse(0, 0), parse(1, b'0'), parse(1, b'1')), (Some(OFF), Some(OFF), Some(SERIAL)));
        assert_eq!((parse(1, b'2'), parse(1, b'3')), (Some(BESIDE), Some(TURNS)));
        assert_eq!((parse(1, b'4'), parse(1, b'x'), parse(2, b'1')), (None, None, None));
    }

    /// Only 3 changes the simulation between its halves; 1 and 2 never go back to X4's place.
    #[test]
    fn the_halves_of_2_stay_in_the_new_place() {
        assert_eq!((place(OFF, true), place(OFF, false)), (Place::Own, Place::Own));
        assert_eq!((place(SERIAL, true), place(SERIAL, false)), (Place::After, Place::After));
        assert_eq!((place(BESIDE, true), place(BESIDE, false)), (Place::Beside, Place::After));
        assert_eq!((place(TURNS, true), place(TURNS, false)), (Place::Beside, Place::Own));
    }

    /// Only a gated step asks for the hook: before the first one, and after the stop, its absence refuses nothing.
    #[test]
    fn a_step_without_the_hook_is_refused() {
        assert!(placeless(true, 1, false));
        assert!(!placeless(true, 1, true));
        assert!(!placeless(true, 0, false));
        assert!(!placeless(false, 1, false));
    }

    /// A run leaves out the call of its own step, once.
    #[test]
    fn one_call_is_left_out() {
        let ran = AtomicU64::new(7);
        assert!(take(&ran, 7));
        assert!(!take(&ran, 7));
        ran.store(7, Relaxed);
        assert!(!take(&ran, 8));
        assert!(!take(&ran, 7));
        assert!(!take(&ran, 0));
    }
}
