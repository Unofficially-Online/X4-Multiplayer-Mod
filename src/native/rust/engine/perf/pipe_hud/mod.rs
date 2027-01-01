//! Station "HUD" of the assembly line (`X4MP_PIPE_HUD`, default `4`): X4's UI move (HUD, menus, map) runs on a helper while
//! the MoveWorker goes on with the step's slots 7..9 (animation, sound), where nothing of the simulation moves an object.
//! `1` = the new order alone (the probe's step first, X4's UI move after it, both on the MoveWorker); `2` = the UI move on
//! the helper (`ui_replay::ui_thread`'s worker and rendezvous); it is waited for before slot 10, which draws the UI.
//! `3` = on the helper inside slot 10, beside the walk of the player's camera (`cameras.rs`); `4` = as 3 in the steps where
//! that saves more than the picture window, which such a step keeps shut (`choice.rs`), else the base's way; on foot too,
//! unless `X4MP_HUD_ON_FOOT` is 0 (`seat.rs`): then every step there, and for a while after, goes as with `1`.
//!
//! What it adds to `X4MP_UI_THREAD=5`, which waited 2.2 ms a step for a helper that also ran our probe:
//! - The probe's step (the lockstep work: it writes the world) runs on the MoveWorker, before the hand-over, once a step
//!   (`step_driver::step_first`). Only X4's own UI goes to the helper. A player's command is still only queued by the UI
//!   replay's capture and taken by the probe's next step, on every client alike.
//! - Both threads answer as the frame thread (`x4::gate::frame_thread`, core/gate/hud_thread.h): the simulation's rules in
//!   slots 7..9 do not change because the UI left. "Inside the UI move" is said per thread.
//! - The helper runs on the simulation's cores (their cache holds what the HUD reads), which wait then;
//!   `X4MP_PIPE_HUD_CORES=pres` puts it on the presentation's.
pub(crate) mod cameras;
pub(crate) mod choice;
mod foot_way;
mod outlines;
mod seat;
pub(crate) mod sound;
pub(crate) mod view_blocks;
pub(crate) mod view_switch;

use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Row, os, perf_hooks};

use super::step_parts::{self, Part};
use super::{ab, pipe_events, pipe_sound, switches};
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The order alone, both parts on the MoveWorker.
const ORDER: u32 = 1;
/// X4's UI move on the helper.
const HELPER: u32 = 2;
/// The same beside the player's camera, in slot 10.
const CAMERA: u32 = 3;
/// Beside the camera or beside the picture window's job, whichever saves more.
const CHOICE: u32 = 4;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Steps the probe ran by itself ahead of X4's UI move.
static FIRST: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static FIRST_NS: AtomicU64 = AtomicU64::new(0);
/// Steps in the old order: no kept step function yet, or a session that ended.
static OLD_ORDER: AtomicU64 = AtomicU64::new(0);
/// UI moves that ran on the helper.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Their time on the helper, nanoseconds.
static MOVED_NS: AtomicU64 = AtomicU64::new(0);
/// Those of a client whose ship is not X4's player: they took the presentation scope along (`pres_ui_lend`).
static OTHER: AtomicU64 = AtomicU64::new(0);
/// The MoveWorker asked for the helper's end before slot 10 (`join_now`) and a UI move was running.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// UI moves that stayed because the event queues were not there (`X4MP_PIPE_EVENTS`).
static NO_QUEUE: AtomicU64 = AtomicU64::new(0);
/// Queued events and listener calls of the helper, applied at its join.
static APPLIED: AtomicU64 = AtomicU64::new(0);
/// UI moves after the probe's step on the MoveWorker (mode 1, a comparison's off half, a refused hand-over).
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static STAYED_NS: AtomicU64 = AtomicU64::new(0);

/// `X4MP_PIPE_HUD`'s value: one digit, 1 to 4; anything else is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => ORDER,
        (1, b'2') => HELPER,
        (1, b'3') => CAMERA,
        (1, b'4') => CHOICE,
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
    let read = parse(switches::setting(c"X4MP_PIPE_HUD", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// The station is asked for: the probe hands its step to the step driver, the helper's entry is on.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// The helper runs beside slots 7..9, never inside slot 10.
pub(crate) fn beside_slots() -> bool {
    mode() == HELPER
}

/// This step's UI move leaves the MoveWorker's order (`X4MP_AB`'s off half and mode 1 keep it, mode 4 also while the player
/// does not sit). Asked once a step, behind our own step.
pub(crate) fn lends() -> bool {
    let seated = mode() != CHOICE || seat::settled();
    seated && mode() >= HELPER && ab::on(ab::Change::PipeHud) && (mode() >= CAMERA || sound::ordered())
}

/// The picture window may not open now. Its job keeps X4's player's own view and eye aside, shows its slot's and puts
/// back what it kept: beside a lent presentation scope (clients 2 and up) it kept the slot's, and X4's player stayed at
/// that slot's ship in the simulation. In a step whose UI move waits for slot 10 this thread draws.
pub(crate) fn holds_picture() -> bool {
    cameras::waits()
        || (ui_thread::pending_here() && crate::presentation::render::render_rng::early::presenting_other())
}

/// Put the calling helper on its cores.
pub(crate) fn pin_helper() {
    let mut text = [0; 8];
    let length = switches::setting(c"X4MP_PIPE_HUD_CORES", &mut text) as usize;
    if text.get(..length) == Some(b"pres") {
        let _ = perf_hooks::pin_pres_thread();
    } else {
        let _ = perf_hooks::pin_sim_worker_thread();
    }
}

/// The probe's step by itself, before X4's UI move; false: it did not run (the old order then).
pub(crate) fn probe_first(run: impl FnOnce() -> bool) -> bool {
    let start = os::now_ns();
    if !run() {
        OLD_ORDER.fetch_add(1, Relaxed);
        return false;
    }
    let ns = os::now_ns().saturating_sub(start);
    FIRST.fetch_add(1, Relaxed);
    FIRST_NS.fetch_add(ns, Relaxed);
    step_parts::add(Part::OwnStep, ns);
    true
}

/// One UI move of `ns` ended, on the helper (with the sound update it took along) or not.
pub(crate) fn moved(helper: bool, ns: u64) {
    let (count, time) = if helper { (&MOVED, &MOVED_NS) } else { (&STAYED, &STAYED_NS) };
    count.fetch_add(1, Relaxed);
    time.fetch_add(ns, Relaxed);
    if !helper {
        step_parts::add(Part::MenusHere, ns);
    }
    choice::UI.took(ns.saturating_sub(if helper { pipe_sound::inside() } else { 0 }));
}

/// A UI move was handed over with another slot's presentation scope.
pub(crate) fn lent(other: bool) {
    OTHER.fetch_add(u64::from(other), Relaxed);
}

/// The event queues are off or refused: the UI move stays on the MoveWorker.
pub(crate) fn no_queue() {
    NO_QUEUE.fetch_add(1, Relaxed);
}

/// `count` queued calls of one UI move were applied.
pub(crate) fn applied(count: usize) {
    APPLIED.fetch_add(count as u64, Relaxed);
}

/// The MoveWorker needs what the running UI move holds (the presentation scope's bytes, a UI listener)
/// from a mid-operation join ((d) ui_delivery, (e) pilot_slots/scope, (f) hud_thread.h): never runs a UI
/// move inline here; always waits cleanly with `pipe_events::LOCK` released.
pub(crate) fn join_now() {
    EARLY.fetch_add(u64::from(wait_mid_operation()), Relaxed);
}

/// Mid-operation join at (d)/(e)/(f): releases `pipe_events::LOCK` and waits only (never steals inline).
fn wait_mid_operation() -> bool {
    let out = ui_thread::pending_here();
    if out {
        pipe_sound::turn::joining();
        pipe_events::unlocked(ui_thread::drain_mid_operation);
    }
    out
}

/// Normal-place join ((c) before sound update): releases `pipe_events::LOCK` and joins or takes inline. The caller may
/// stand inside a post, whose wrapper holds the event lock (a player's scope entered for an event: `pilot_death`): the
/// helper may need it to end.
/// Beside the camera (modes 3 and 4) no way there is known, but the reason is narrow: X4's drawing of the player's camera
/// does post, 'camera entered / left' (0x982ac0 > 0x9829f0 > 0x97dff0), and no scope is entered for these two. A lock
/// that is held here shows in no counter: the step stands.
fn wait_here() -> bool {
    let out = ui_thread::pending_here();
    if out {
        pipe_sound::turn::joining();
        pipe_events::unlocked(ui_thread::drain_if_pending);
    }
    out
}

/// X4's entries as they were (the gate's stop).
pub(crate) fn restore() -> bool {
    let cameras = cameras::restore() & view_blocks::restore() & view_switch::restore();
    crate::perf::background::sound_entry::restore() && cameras // client 1's entry, if the window did not give it back
}

/// C's `x4phud_join_now` (core/gate/hud_thread.h `hud_join`).
mod to_c {
    x4::c_api_function! {
        [] x4phud join_now() = super::join_now()
    }
}

/// The station's fields of the `PERF_ENGINE` row (cumulative; the waits and the overlap are `uit_*`).
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("phud", mode());
    for (name, value) in [
        ("phud_helper", &MOVED),
        ("phud_helper_ns", &MOVED_NS),
        ("phud_main", &STAYED),
        ("phud_main_ns", &STAYED_NS),
        ("phud_other", &OTHER),
        ("phud_join_early", &EARLY),
        ("phud_join_sound", sound::waited()),
        ("phud_no_queue", &NO_QUEUE),
        ("phud_applied", &APPLIED),
        ("phud_probe", &FIRST),
        ("phud_probe_ns", &FIRST_NS),
        ("phud_old_order", &OLD_ORDER),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    cameras::fields(row);
    choice::fields(row);
    seat::fields(row);
    view_blocks::fields(row);
    view_switch::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the three documented values switch the station on.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!(parse(0, 0), 0);
        assert_eq!(parse(1, b'0'), 0);
        assert_eq!(parse(1, b'1'), ORDER);
        assert_eq!(parse(1, b'2'), HELPER);
        assert_eq!(parse(1, b'3'), CAMERA);
        assert_eq!(parse(1, b'4'), CHOICE);
        assert_eq!(parse(1, b'5'), 0);
        assert_eq!(parse(2, b'2'), 0);
    }

    /// A refused step counts as the old order and is not timed.
    #[test]
    fn a_step_that_did_not_run_is_the_old_order() {
        let before = (FIRST.load(Relaxed), OLD_ORDER.load(Relaxed));
        assert!(!probe_first(|| false));
        assert!(probe_first(|| true));
        assert!(FIRST.load(Relaxed) > before.0 && OLD_ORDER.load(Relaxed) > before.1);
    }
}
