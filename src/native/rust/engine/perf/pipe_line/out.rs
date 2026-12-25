//! A measurement, no station: `X4MP_PIPE_LINE_OUT=sound,anim` leaves X4's sound update (VBI slot 9) or its character
//! animation (slot 8) out, so the step's time shows the most a helper for it can ever save. With
//! `X4MP_AB=t23 X4MP_AB_OF=pipe_sound/pipe_anim` a slot is out only in its "on" halves. Only for one player alone: a
//! game with people in it would be silent, its people stiff, and the simulation reads how far an animation has come.
//! `room` leaves nothing out: every step hands the line an empty part, which tries the line itself and measures the time
//! from the end of slot 10 to X4's drain of dead components (`pl_room_ns`): the most a part without doors can have.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::hook::Code;
use x4::{Address, Row, image, os, patch};

use crate::determinism::attention::view_points::c_api::local_slot;
use crate::perf::ab::{self, Change};
use crate::perf::background::sound_entry;
use crate::perf::switches;

use super::line;

/// XGfx::SCharacterBaseClass's XVbiHandler vtable, slot 1: the character animation, VBI slot 8.
const ENTRY: u32 = 0x2c9_0ad0;
/// X4's function there.
const MOVE: u32 = 0x129_f370;
/// That function.
type Move = extern "C" fn(Opaque);

/// The sound is left out.
const SOUND: u32 = 1;
/// The animation is left out.
const ANIM: u32 = 2;
/// An empty part each step.
const ROOM: u32 = 4;
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// What is left out.
static WHAT: AtomicU32 = AtomicU32::new(UNREAD);
/// The first step that may be one short: the boot has settled long before.
const FIRST_TICK: u64 = 30;

/// Not tried in this session.
const UNTRIED: u32 = 0;
/// The animation's entry is ours.
const OURS: u32 = 1;
/// It was not X4's: nothing is left out.
const REFUSED: u32 = 2;
/// Whose the entry is.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);

/// Sound updates left out.
static SOUND_OUT: AtomicU64 = AtomicU64::new(0);
/// Animations left out.
static ANIM_OUT: AtomicU64 = AtomicU64::new(0);
/// Animations X4 ran.
static ANIM_RUN: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static ANIM_NS: AtomicU64 = AtomicU64::new(0);

/// The switch's value: names between commas; an unknown one is none.
fn parse(text: &[u8]) -> u32 {
    text.split(|c| *c == b',').fold(0, |all, word| {
        all | match word {
            b"sound" => SOUND,
            b"anim" => ANIM,
            b"room" => ROOM,
            _ => 0,
        }
    })
}

/// What is left out, read once.
fn what() -> u32 {
    let known = WHAT.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 16];
    let length = switches::setting(c"X4MP_PIPE_LINE_OUT", &mut text) as usize;
    let read = parse(text.get(..length).unwrap_or(&[]));
    WHAT.store(read, Relaxed);
    read
}

/// The measurement is asked for.
pub(super) fn requested() -> bool {
    what() != 0
}

/// Our function as an address.
fn ours() -> Address {
    Code::of::<Move>(anim_move).address()
}

/// Frame thread, step `tick` begins: the animation's entry becomes ours, once.
pub(super) fn step_begin(tick: u64) {
    if what() == 0 || tick < FIRST_TICK || local_slot() >= 2 || STATE.load(Relaxed) != UNTRIED {
        return;
    }
    let taken = image::mapped(ENTRY)
        && image::mapped(MOVE)
        && patch::swap_entry(image::address(ENTRY), image::address(MOVE), ours());
    STATE.store(if taken { OURS } else { REFUSED }, Release);
}

/// The empty part.
fn nothing(_: Address) {}

/// VBI slot 8 (MoveWorker): X4's animation or nothing. The sound's entry is taken here, ahead of slot 9.
extern "C" fn anim_move(object: Opaque) {
    if what() & SOUND != 0 {
        let _ = sound_entry::joins();
    }
    if what() & ROOM != 0 {
        let _ = line::hand(nothing, Address::NULL);
    }
    if what() & ANIM != 0 && ab::on(Change::PipeAnim) {
        ANIM_OUT.fetch_add(1, Relaxed);
        return;
    }
    let start = os::now_ns();
    if let Some(original) = image::address(MOVE).as_c_fn::<Move>() {
        original(object);
    }
    ANIM_RUN.fetch_add(1, Relaxed);
    ANIM_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// `sound_entry`, behind its joins: this step's sound update is left out.
pub(crate) fn sound() -> bool {
    let out = STATE.load(Acquire) == OURS && what() & SOUND != 0 && ab::on(Change::PipeSound);
    if out {
        SOUND_OUT.fetch_add(1, Relaxed);
    }
    out
}

/// X4's entry back; false when it is not ours any more.
pub(super) fn restore() -> bool {
    STATE.swap(UNTRIED, Relaxed) != OURS
        || patch::swap_entry(image::address(ENTRY), ours(), image::address(MOVE))
}

/// The `PERF_ENGINE` row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("plo_what", u64::from(what()));
    row.u64("plo_state", u64::from(STATE.load(Relaxed)));
    row.u64("plo_sound_out", SOUND_OUT.load(Relaxed));
    row.u64("plo_anim_out", ANIM_OUT.load(Relaxed));
    row.u64("plo_anim_run", ANIM_RUN.load(Relaxed));
    row.u64("plo_anim_ns", ANIM_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names pick what is left out; unset or unknown: nothing.
    #[test]
    fn the_names_pick_what_is_left_out() {
        assert_eq!((parse(b""), parse(b"1"), parse(b"sounds")), (0, 0, 0));
        assert_eq!((parse(b"sound"), parse(b"anim"), parse(b"anim,sound")), (SOUND, ANIM, SOUND | ANIM));
        assert_eq!(parse(b"sound,anim,room"), SOUND | ANIM | ROOM);
    }
}
