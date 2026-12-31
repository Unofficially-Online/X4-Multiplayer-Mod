//! Station "SOUND" of the assembly line (`X4MP_PIPE_SOUND`, default `2`): X4's sound update (VBI slot 9: every voice is
//! placed, faded, started and stopped) leaves the MoveWorker. Slot 9 only keeps it; the UI's helper runs it right behind
//! X4's UI move, beside the walk of the player's camera in slot 10 (`pipe_hud::cameras`, `X4MP_PIPE_HUD` 3 or 4).
//! `1` = the same new place on the MoveWorker, one after the other, with checks; `2` = on the helper; `3` = on the helper
//! where the walk is long enough for both, else on the MoveWorker right behind the walk, while the helper finishes the UI
//! move: where the UI is the longer one (a battle, an open menu) the MoveWorker only waited there, and the update behind
//! the UI saved nothing. X4's voices then change hands by `turn`.
//!
//! Why there and not on a thread of its own:
//! - The world stands still in slot 10, so the update asks the emitters themselves, as X4 does; nothing is copied.
//! - X4's UI starts and stops voices and the voices' tree has no lock: on one thread the two keep X4's order, UI first.
//! - Slot 10's presentation scope is open for both threads, so clients 2 and up hear from their own seat as in slot 9;
//!   the listener's room is theirs from the hand-over to the join (`listen`, `settle`).
//! - X4's render of the camera frees ended shakes, which the update follows for every voice: a step in which one ends
//!   stays on the MoveWorker, one after the other (`cameras::effect_ends`), as the UI move does.
//! - It cannot make a step longer: the camera's walk is waited for either way, max(walk, UI + sound) <= sound + max(walk, UI).
//!
//! A step whose picture goes to the picture window has the update at slot 9, as before. The update writes voices, the
//! music's state and OpenAL's, nothing of the simulation: whether it ran here, there or not at all is no part of a result.
pub(crate) mod turn;
mod voices;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::sfx_base::proposed::function::MOVE;
use x4::data::sound_manager;
use x4::{Address, Global, Row, gate, image, os, tls};

use super::background::sound_entry;
use super::pipe_hud::{cameras, choice::Typical};
use super::{ab, pipe_events, switches};
use crate::players::slots::pilot_present::c_api as present;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// X4's XSfx::Base::Move.
type Update = extern "C" fn(Opaque);

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The new place on the MoveWorker, with checks.
const VERIFY: u32 = 1;
/// On the UI's helper.
const HELPER: u32 = 2;
/// There, or on the MoveWorker behind the walk, beside the rest of the UI move.
const EITHER: u32 = 3;
/// The sound manager's byte "start the device over": such an update stays in slot 9.
const DEVICE_AGAIN: usize = 0x60;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// The sound manager of the update slot 9 kept; 0: none. Whoever takes it runs it, once.
static KEPT: AtomicUsize = AtomicUsize::new(0);
/// The step it belongs to.
static KEPT_TICK: AtomicU64 = AtomicU64::new(0);
/// The listener's room is this client's slot's (`listen`).
static LISTENING: Global<bool> = Global::new(false);
/// This step's update is the MoveWorker's, behind the walk (`place`). Read by the helper.
static BEHIND_WALK: AtomicBool = AtomicBool::new(false);

/// The update's time, on whichever thread.
static TYPICAL: Typical = Typical::new();
/// The last one on the helper, nanoseconds: it is inside the helper's UI time.
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// Updates on the helper.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static BESIDE_NS: AtomicU64 = AtomicU64::new(0);
/// Updates on the MoveWorker in slot 10.
static HERE: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static HERE_NS: AtomicU64 = AtomicU64::new(0);
/// Updates on the MoveWorker behind the walk, beside the UI move.
static AFTER: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static AFTER_NS: AtomicU64 = AtomicU64::new(0);
/// Updates that stayed in slot 9.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Updates left out: the step's picture never came.
static UNDRAWN: AtomicU64 = AtomicU64::new(0);
/// Updates still there after the join (must stay 0).
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Updates that moved the thread's simulation random word (must stay 0).
static DRAWS: AtomicU64 = AtomicU64::new(0);
/// Events and listener calls the update queued on the helper (must stay 0).
static EVENTS: AtomicU64 = AtomicU64::new(0);
/// Verify: walks of the camera with all voices compared before and after.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Of them, those in which a voice came, went or changed: the walk touches what the update holds (must stay 0).
static TOUCHED: AtomicU64 = AtomicU64::new(0);
/// Voices in the last comparison.
static VOICES: AtomicU64 = AtomicU64::new(0);

/// `X4MP_PIPE_SOUND`'s value: `1` to `3`; anything else is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => VERIFY,
        (1, b'2') => HELPER,
        (1, b'3') => EITHER,
        _ => 0,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let read = parse(switches::setting(c"X4MP_PIPE_SOUND", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// The station is asked for.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Slot 6, the UI move was kept for slot 10: client 1's table entry of slot 9 is ours from here on (clients 2 and up
/// have pilot_present's).
pub(crate) fn prepare() {
    if requested() {
        sound_entry::joins();
    }
}

/// Slot 9 on the MoveWorker, X4's sound update of `manager`: true when slot 10 runs it.
pub(crate) fn keep(manager: Opaque) -> bool {
    if !requested() {
        return false;
    }
    UNDRAWN.fetch_add(u64::from(KEPT.swap(0, AcqRel) != 0), Relaxed);
    let device_again = Address::new(manager.value()).offset(DEVICE_AGAIN).read::<u8>() != Some(0);
    let kept =
        ab::on(ab::Change::PipeSound) && ui_thread::on_move_thread() && cameras::waits() && !device_again;
    if kept {
        KEPT_TICK.store(gate::tick(), Relaxed);
        KEPT.store(manager.value(), Release);
    } else {
        STAYED.fetch_add(1, Relaxed);
    }
    kept
}

/// An update waits for this step's slot 10.
fn waits() -> bool {
    kept_in(gate::tick)
}

/// An update is kept, and its step is `now`.
fn kept_in(now: impl FnOnce() -> u64) -> bool {
    KEPT.load(Acquire) != 0 && KEPT_TICK.load(Relaxed) == now()
}

/// Verify: the UI move and the update stay on the MoveWorker, so that the camera's walk is alone.
pub(crate) fn alone() -> bool {
    mode() == VERIFY && waits()
}

/// MoveWorker, slot 10 inside its scope, before the hand-over: the listener's room is this client's own slot's, from
/// X4's own routine, as in slot 9 (clients 2 and up).
pub(crate) fn listen() {
    if waits() {
        present::sound_listen();
        LISTENING.set(true);
    }
}

/// The walk is long enough for the UI move and the update behind it.
fn fits(ui: u64, sound: u64, walk: u64) -> bool {
    ui + sound <= walk
}

/// The two sides of a step beside the camera, the helper's and the MoveWorker's, by their typical times: the shorter one
/// is what the step saves. The update goes along with one of them.
pub(crate) fn sides(ui: u64, walk: u64) -> (u64, u64) {
    let sound = if mode() >= HELPER && ab::on(ab::Change::PipeSound) { TYPICAL.get() } else { 0 };
    split(mode() == EITHER && !turn::refused(), ui, sound, walk)
}

/// `sides` for these times; `either`: the update may follow the walk.
fn split(either: bool, ui: u64, sound: u64, walk: u64) -> (u64, u64) {
    if either && !fits(ui, sound, walk) { (ui, walk + sound) } else { (ui + sound, walk) }
}

/// MoveWorker, before the hand-over of a UI move of typically `ui` beside a walk of `walk` nanoseconds: whose the kept
/// update is. Only the thread is chosen, never what the update does.
pub(crate) fn place(ui: u64, walk: u64) {
    let behind_walk = mode() == EITHER && waits() && !fits(ui, TYPICAL.get(), walk) && turn::ready();
    if behind_walk {
        turn::open();
    }
    BEHIND_WALK.store(behind_walk, Release);
}

/// MoveWorker, behind the walk, the UI move still out: the update of a step `place` left here. When the UI has touched a
/// voice it runs after the join (`settle`).
pub(crate) fn after_walk() {
    if BEHIND_WALK.load(Relaxed) && waits() {
        turn::update(run);
    }
}

/// X4's sound update, when this step's slot 9 kept it: behind the UI move, on the thread that ran that one, or where
/// `place` put it. One of an earlier step, whose picture never came, is left for `keep` to count.
pub(crate) fn run() {
    if !waits() || (BEHIND_WALK.load(Acquire) && ui_thread::on_helper()) {
        return;
    }
    let manager = KEPT.swap(0, AcqRel);
    if manager == 0 {
        return;
    }
    let Some(update) = image::address(MOVE.rva).as_c_fn::<Update>() else { return };
    let helper = ui_thread::on_helper();
    let word = tls::random_word();
    let queued = pipe_events::waiting();
    let start = os::now_ns();
    update(Opaque::of_value(manager));
    let took = os::now_ns().saturating_sub(start);
    EVENTS.fetch_add(pipe_events::waiting().saturating_sub(queued) as u64, Relaxed);
    DRAWS.fetch_add(u64::from(tls::random_word() != word), Relaxed);
    TYPICAL.took(took);
    let (count, time) = match (helper, turn::updating()) {
        (true, _) => (&BESIDE, &BESIDE_NS),
        (false, true) => (&AFTER, &AFTER_NS),
        (false, false) => (&HERE, &HERE_NS),
    };
    count.fetch_add(1, Relaxed);
    time.fetch_add(took, Relaxed);
    if helper {
        INSIDE.store(took, Relaxed);
    }
}

/// X4's sound update ran in slot 9 in `ns` (client 1).
pub(crate) fn stayed(ns: u64) {
    TYPICAL.took(ns);
}

/// The time of the helper's last update, once.
pub(crate) fn inside() -> u64 {
    INSIDE.swap(0, Relaxed)
}

/// All voices as they are now, before the camera's walk (verify only).
pub(crate) fn look() -> Option<voices::Seen> {
    if mode() != VERIFY || !LISTENING.get() {
        return None;
    }
    let manager = image::load_global(&sound_manager::global::INSTANCE);
    (!manager.is_null()).then(|| voices::seen(manager))
}

/// MoveWorker, the helper is done and the walk is over: no update is left behind, no voice was touched by the walk
/// (`before`), and the listener's room is X4's again.
pub(crate) fn settle(before: Option<voices::Seen>) {
    if let Some(before) = before
        && let Some(after) = look()
    {
        WALKS.fetch_add(1, Relaxed);
        TOUCHED.fetch_add(u64::from(after != before), Relaxed);
        VOICES.store(after.count(), Relaxed);
    }
    let behind_walk = BEHIND_WALK.swap(false, AcqRel);
    if behind_walk {
        turn::close();
    }
    if waits() {
        LEFT.fetch_add(u64::from(!behind_walk), Relaxed);
        run();
    }
    if LISTENING.get() {
        LISTENING.set(false);
        present::sound_unlisten();
    }
}

/// The gate's stop: nothing is kept (`sound_entry` gives X4's table entry back), X4's entries are X4's; false when one
/// is not ours any more.
pub(crate) fn restore() -> bool {
    KEPT.store(0, Release);
    turn::restore()
}

/// The station's fields of the `PERF_ENGINE` row (cumulative).
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("psnd", mode());
    for (name, value) in [
        ("psnd_beside", &BESIDE),
        ("psnd_beside_ns", &BESIDE_NS),
        ("psnd_here", &HERE),
        ("psnd_here_ns", &HERE_NS),
        ("psnd_after", &AFTER),
        ("psnd_after_ns", &AFTER_NS),
        ("psnd_slot9", &STAYED),
        ("psnd_undrawn", &UNDRAWN),
        ("psnd_left", &LEFT),
        ("psnd_draws", &DRAWS),
        ("psnd_events", &EVENTS),
        ("psnd_walks", &WALKS),
        ("psnd_touched", &TOUCHED),
        ("psnd_voices", &VOICES),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.u64("psnd_typ", TYPICAL.get());
    if mode() == EITHER {
        turn::fields(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the two documented values switch the station on.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!(parse(0, 0), 0);
        assert_eq!(parse(1, b'0'), 0);
        assert_eq!(parse(1, b'1'), VERIFY);
        assert_eq!(parse(1, b'2'), HELPER);
        assert_eq!(parse(1, b'3'), EITHER);
        assert_eq!(parse(1, b'4'), 0);
        assert_eq!(parse(2, b'2'), 0);
    }

    /// The update goes along with the shorter side, and the step saves the shorter side's time.
    #[test]
    fn the_update_goes_with_the_shorter_side() {
        assert_eq!(split(true, 2_500, 1_100, 4_400), (3_600, 4_400)); // a long walk: behind the UI
        assert_eq!(split(true, 7_200, 1_100, 7_000), (7_200, 8_100)); // a long UI: behind the walk
        assert_eq!(split(false, 7_200, 1_100, 7_000), (8_300, 7_000)); // value 2 has no choice
        assert_eq!(split(true, 3_000, 0, 2_400), (3_000, 2_400)); // off: nothing goes along
        assert!(fits(3_000, 1_000, 4_000) && !fits(3_000, 1_001, 4_000));
    }

    /// Off, slot 9 keeps its update, the choice counts no sound and slot 10 has nothing to do; and a kept one belongs to
    /// its own step (one test: both use the same place).
    #[test]
    fn off_changes_nothing_and_a_kept_one_has_its_step() {
        assert!(!requested() && !keep(Opaque::of_value(0x1000)) && !alone());
        assert_eq!(sides(3_000, 2_000), (3_000, 2_000));
        place(3_000, 2_000);
        after_walk();
        assert!(!BEHIND_WALK.load(Relaxed));
        assert!(look().is_none());
        run();
        assert_eq!((BESIDE.load(Relaxed), HERE.load(Relaxed), STAYED.load(Relaxed)), (0, 0, 0));
        KEPT_TICK.store(7, Relaxed);
        KEPT.store(0x1000, Release);
        assert!(kept_in(|| 7) && !kept_in(|| 8));
        assert!(restore());
        assert!(!kept_in(|| 7));
    }

    /// The helper's time is given to the choice once.
    #[test]
    fn the_time_inside_is_given_once() {
        INSIDE.store(1_600, Relaxed);
        assert_eq!((inside(), inside()), (1_600, 0));
    }
}
