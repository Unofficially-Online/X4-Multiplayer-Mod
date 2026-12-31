//! X4's AI scripts beside the radar's pass too (X4MP_V4_RADAR, only together with X4MP_V3_SCRIPTS=2): in their new place
//! the frame thread stands at the radar's join before the first script, for nothing a script needs.
//!   0 (unset)  off: the radar's pass is joined first and the scripts see what it wrote.
//!   1          joined first, but the scripts see the radar as at its publish (below): the simulation of 2, for the
//!              comparison.
//!   2          the scripts run beside it, it is joined behind them. X4MP_AB with X4MP_AB_OF=v4_radar makes its off
//!              halves join first, like 1: the test of "the same".
//! 0 AND 1 ARE NOT THE SAME GAME: with 1 and 2 a script's question about a contact is answered from the radar pass before
//! this step's, which is what it saw in X4's own place. Every client of a session needs 0, or every client 1 or 2.
//!
//! What keeps it in order, by what the radar's thread shares with a script:
//! 1. Its units (contacts, factor). The five game functions that only read a unit (`READERS`) get the copy that the
//!    pathing jobs get (determinism/scripts/radar/gravidar_shadow, its window is open until the pass's join), always,
//!    also when the radar is over. Whoever else asks for a unit may write it: the radar is joined first (`lookup`).
//!    A retired unit (its object left the radar) is replaced by an empty one in the radar's next pass: its factor is
//!    the empty one's from the start (`factor`).
//!    A mission script that a ship's script starts from inside itself (an event delivered at once) runs in this place too.
//!    It gets no copy but this step's units, the radar joined before: what it sees in its own place (`answer`).
//! 2. What it reads live of the world (an object's pose, its state, its end): the places that make a script wait for
//!    the pathing pass (pipe_path/writers) make it wait for the radar as well (`before_change`).
//! 3. Its events: kept apart until the scripts are over (`radar_posts`).
//!
//! None of these asks whether the radar is over, only how long the wait is depends on it.
//!
//! Rows: v4r the switch; v4r_late steps whose radar was joined behind the scripts or by one of them, v4r_first those of
//! 1 and of the off halves; v4r_copies answers from the copies; v4r_unit_waits and v4r_change_waits the joins by 1 and 2;
//! v4r_missions the questions of mission scripts from inside a ship's script, the same on every PC as v4r_copies is;
//! v4r_foreign changes by another thread while the radar ran (0, or the proof is void); v4r_kept and v4r_back the events.
//! What is left of the wait: GRAVIDAR_OVERLAP's sum_wait_us.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::gravidar_unit;
use x4::{Address, Row, gate, image};

use super::super::ab::{self, Change};
use super::super::switches;
use super::radar_posts;
use crate::determinism::navigation::path_parallel::c_api;
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::determinism::scripts::radar::gravidar_shadow;

/// Off.
const OFF: u32 = 0;
/// The copies, the radar joined first.
#[cfg(test)]
const FIRST: u32 = 1;
/// The copies, the radar joined behind the scripts.
const BESIDE: u32 = 2;

/// Of X4's 35 callers of the unit lookup, those that only read what a copy has: whether it has a contact, a ship's
/// attack strength, the two script questions about contacts, the unit's factor. (Entry, bytes.)
const READERS: [(u32, usize); 5] =
    [(0x010b_3400, 79), (0x004f_43d0, 5630), (0x00b8_d130, 918), (0x00c4_f820, 1063), (0x010b_3450, 97)];

/// The lookup's answers (C: gshadow_entry_hook).
const LIVE: i32 = 0;
/// A copy as at the publish.
const COPY: i32 = 1;
/// The unit itself, the radar's pass joined before.
const JOIN: i32 = 2;

/// This session's value, once the radar's copies are there (`copies_installed`).
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// What the arm was asked for: X4's start arms the radar's copies after the path.
static WANTED: AtomicU32 = AtomicU32::new(OFF);
/// The scripts of this step run now, or next, with the copies (frame thread writes).
static OPEN: AtomicBool = AtomicBool::new(false);
/// The radar's pass is still to be joined (frame thread writes).
static LATE: AtomicBool = AtomicBool::new(false);
/// Steps joined late; steps joined first; answers from copies; joins for a unit; joins for a change; foreign changes;
/// questions of mission scripts.
static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
/// Their names.
const NAMES: [&str; 7] = [
    "v4r_late",
    "v4r_first",
    "v4r_copies",
    "v4r_unit_waits",
    "v4r_change_waits",
    "v4r_foreign",
    "v4r_missions",
];

/// The switch: '0'..='2'; anything else is refused.
fn parse(length: u32, first: u8) -> Option<u32> {
    match (length, first) {
        (0, _) => Some(OFF),
        (1, b'0'..=b'2') => Some(u32::from(first - b'0')),
        _ => None,
    }
}

/// Why `value` cannot be had with these scripts (`beside`: X4MP_V3_SCRIPTS is 2) and this gate; "" it can.
fn refusal(value: Option<u32>, beside: bool, joins: bool) -> &'static str {
    match value {
        None => "v4_value",
        Some(OFF) => "",
        Some(_) if !beside => "v4_scripts",
        Some(_) if !joins => "v4_shadow",
        Some(_) => "",
    }
}

/// The value from now on, `now` the one in force: the wanted one as soon as the radar's copies are there and `posts`
/// (the radar's events, asked once) is taken. Err: why it cannot be had.
fn next(wanted: u32, now: u32, copies: bool, posts: impl FnOnce() -> bool) -> Result<u32, &'static str> {
    if wanted == now || !copies {
        Ok(now)
    } else if posts() {
        Ok(wanted)
    } else {
        Err("v4_posts")
    }
}

/// The station's arm, `beside` the scripts beside the pass: "" or why it refuses.
pub(super) fn arm(beside: bool) -> &'static str {
    for count in &COUNTS {
        count.store(0, Relaxed);
    }
    OPEN.store(false, Relaxed);
    LATE.store(false, Relaxed);
    MODE.store(OFF, Relaxed);
    WANTED.store(OFF, Relaxed);
    let mut text = [0; 4];
    let length = switches::setting(c"X4MP_V4_RADAR", &mut text);
    let value = parse(length, text[0]);
    let refused = refusal(value, beside, c_api::radar_joins() != 0);
    if !refused.is_empty() {
        return refused;
    }
    WANTED.store(value.unwrap_or(OFF), Relaxed);
    copies_installed()
}

/// The radar's copies are installed, or the station is armed, whichever comes last (before the first step, frame
/// thread): "" or why it refuses.
pub(super) fn copies_installed() -> &'static str {
    let copies = gravidar_shadow::STATE.installed.is_set();
    match next(WANTED.load(Relaxed), MODE.load(Relaxed), copies, radar_posts::arm) {
        Ok(mode) => {
            MODE.store(mode, Relaxed);
            ""
        }
        Err(why) => why,
    }
}

/// A step begins and the switch is on, but the radar's copies never came.
pub(super) fn missing() -> bool {
    WANTED.load(Relaxed) != MODE.load(Relaxed)
}

/// Off, or still ours (the tick check).
pub(super) fn owned() -> bool {
    MODE.load(Relaxed) == OFF || radar_posts::owned()
}

/// At the stop, the radar's pass over. False: X4 has not got everything back.
pub(super) fn restore() -> bool {
    WANTED.store(OFF, Relaxed);
    MODE.store(OFF, Relaxed);
    OPEN.store(false, Relaxed);
    LATE.store(false, Relaxed);
    radar_posts::restore()
}

/// path_release, the pass laid out and its scripts next (`scripts`), before the radar's join: true when the radar is
/// joined behind the scripts. `beside`: this step's scripts run beside the pass.
pub(super) fn begin(scripts: bool, beside: bool) -> bool {
    let mode = MODE.load(Relaxed);
    if mode == OFF || !scripts {
        return false;
    }
    let late = mode == BESIDE && beside && ab::on(Change::V4Radar);
    OPEN.store(true, Relaxed);
    LATE.store(late, Relaxed);
    COUNTS[usize::from(!late)].fetch_add(1, Relaxed);
    late
}

/// The radar's pass is joined (path_release): its events into X4's queue, unless this step's scripts still run.
pub(super) fn joined() {
    if !OPEN.load(Relaxed) {
        radar_posts::give_back();
    }
}

/// The join that is due (frame thread). Whether there was one.
fn join() -> bool {
    let due = LATE.swap(false, Relaxed);
    if due {
        c_api::pipe_radar();
    }
    due
}

/// The scripts are over (frame thread; the gate may have stopped in them): the radar's pass joined, its events given back.
pub(super) fn end() {
    if OPEN.load(Relaxed) {
        join();
        OPEN.store(false, Relaxed);
        radar_posts::give_back();
    }
}

/// The gate stops, maybe from inside a script: a radar pass that still runs is joined before anything goes back.
pub(crate) fn stop() {
    if gate::on_frame_thread() {
        end();
    }
}

/// `caller` (an address in the running image) is in one of `READERS`.
fn reads_only(caller: usize) -> bool {
    READERS.iter().any(|&(entry, bytes)| caller.wrapping_sub(image::address(entry).value()) < bytes)
}

/// X4's own questions about contacts get the copies as at the publish now, not the units: whoever answers one of them from
/// the units (perf/v3_events) leaves it to X4 meanwhile.
pub(crate) fn answers_from_copies() -> bool {
    OPEN.load(Relaxed)
}

/// X4's unit lookup is asked while the shadow's window is open: what `caller` gets.
pub(crate) fn lookup(caller: usize) -> i32 {
    if !OPEN.load(Relaxed) || !gate::on_frame_thread() {
        return LIVE;
    }
    let reads = reads_only(caller);
    let is_mission = reads && matches!(script_rng::running(), Some(Running::Mission(_)));
    if reads {
        COUNTS[if is_mission { 6 } else { 2 }].fetch_add(1, Relaxed);
    }
    answer(reads, is_mission, LATE.load(Relaxed))
}

/// What a question gets while the scripts of ships run: one that only `reads` the copy, but a mission script's none; all
/// others the unit, and when the radar's pass is still to be joined (`late`), it is before.
fn answer(reads: bool, is_mission: bool, late: bool) -> i32 {
    match (reads && !is_mission, late) {
        (true, _) => COPY,
        (false, true) => JOIN,
        (false, false) => LIVE,
    }
}

/// The lookup's `JOIN`, the caller's bucket lock given back.
pub(crate) fn join_for_unit() {
    COUNTS[3].fetch_add(u64::from(join()), Relaxed);
}

/// Before a script changes what the pass, and so the radar, reads live (pipe_path/writers).
pub(crate) fn before_change() {
    if !LATE.load(Relaxed) {
        return;
    }
    if gate::on_frame_thread() {
        COUNTS[4].fetch_add(u64::from(join()), Relaxed);
    } else {
        COUNTS[5].fetch_add(1, Relaxed);
    }
}

/// The counts (nothing while the switch is unset).
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == OFF {
        return;
    }
    row.uint("v4r", mode);
    for (key, count) in NAMES.into_iter().zip(&COUNTS) {
        row.u64(key, count.load(Relaxed));
    }
    radar_posts::fields(row);
}

/// A copy's factor for the script's thread, the ID's bucket lock held: the unit's own (only the game writes it). Without
/// a unit X4's answer; for a retired one the same, which is what the radar's pass puts in its place at some moment.
pub(crate) fn factor(unit: Address) -> f32 {
    if unit.is_null() || unit.offset(RETIRED).load_plain::<u32>() != 0 {
        1.0
    } else {
        unit.offset(gravidar_unit::RADAR_FACTOR).load_plain::<f32>()
    }
}
/// The mark of a retired unit.
const RETIRED: usize = 0x5c;

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is off; one digit up to 2; anything else is refused.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!((parse(0, 0), parse(1, b'0')), (Some(OFF), Some(OFF)));
        assert_eq!((parse(1, b'1'), parse(1, b'2')), (Some(FIRST), Some(BESIDE)));
        assert_eq!((parse(1, b'3'), parse(1, b'x'), parse(2, b'2')), (None, None, None));
    }

    /// Off needs nothing; on needs the scripts beside the pass and this gate's joins, each by its name.
    #[test]
    fn on_needs_all_it_builds_on() {
        assert_eq!(refusal(Some(OFF), false, false), "");
        assert_eq!(refusal(Some(BESIDE), true, true), "");
        assert_eq!(refusal(None, true, true), "v4_value");
        assert_eq!(refusal(Some(FIRST), false, true), "v4_scripts");
        assert_eq!(refusal(Some(BESIDE), true, false), "v4_shadow");
    }

    /// X4's start arms the path first and the radar's copies later: the switch waits for them and is no refusal till
    /// then. The other order takes it at once. The radar's events are taken once.
    #[test]
    fn the_copies_may_come_after_the_arm() {
        let never = || -> bool { panic!("nothing to take") };
        assert_eq!(next(BESIDE, OFF, false, never), Ok(OFF));
        assert_eq!(next(BESIDE, OFF, true, || true), Ok(BESIDE));
        assert_eq!(next(BESIDE, BESIDE, true, never), Ok(BESIDE));
        assert_eq!(next(BESIDE, OFF, true, || false), Err("v4_posts"));
        assert_eq!(next(OFF, OFF, true, never), Ok(OFF));
    }

    /// A ship's script gets the copy, whether the radar is over or not. Who may write the unit, and a mission script, get the
    /// unit itself, never before the radar is over.
    #[test]
    fn only_a_ship_s_reading_gets_the_copy() {
        assert_eq!([true, false].map(|late| answer(true, false, late)), [COPY; 2]);
        for (reads, is_mission) in [(false, false), (true, true)] {
            assert_eq!([true, false].map(|late| answer(reads, is_mission, late)), [JOIN, LIVE]);
        }
    }

    /// Without a unit X4's answer, with one its own factor; a retired one answers as the empty one that replaces it.
    #[test]
    fn the_factor_is_the_units_own() {
        let mut unit = [0u8; 0x60];
        let set = |unit: &mut [u8; 0x60], at: usize, bytes: [u8; 4]| unit[at..at + 4].copy_from_slice(&bytes);
        set(&mut unit, gravidar_unit::RADAR_FACTOR, 0.25f32.to_ne_bytes());
        assert_eq!(factor(Address::new(unit.as_ptr() as usize)), 0.25);
        set(&mut unit, RETIRED, 1u32.to_ne_bytes());
        assert_eq!(factor(Address::new(unit.as_ptr() as usize)), 1.0);
        assert_eq!(factor(Address::NULL), 1.0);
    }
}
