//! The picture beside the simulation for a player with a company of its own (`X4MP_V3_FACTION_PICTURE`, 0 or unset off).
//! X4 asks "is this the player's" in one word of the process (its player faction). While client k draws in line, that
//! word holds its own company (`faction_present`'s scope); a helper cannot swap it, the simulation reads it at the same
//! time. So `render_rng::early` kept the whole picture in line for every player 2..N with an own company.
//! Only X4's map scenes (the HUD's radar and small map, a menu's map) ask that question while they are drawn, and they
//! draw into targets of their own. So the helper draws all the rest and notes the map scenes that are due
//! (`maps::note`, from `holo_steponly`'s entry in front of every one of them); slot 10 then draws those few on the frame
//! thread, in the scope, with every display module around them, as it does today (`render_rng::renders_set`).
//! `1`: the picture stays in line; X4's word and what the scope swaps with it are watched by the processor's debug
//! registers while anything but a map scene is drawn (`pilot_present/census.h`, set 5), and our own answers count who
//! asks them there. Both must stay 0 (`vfp_asked`, `census=5`): then the helper needs no company. `2`: on.
//! Presentation only: nothing here reads or writes the simulation's state.
pub(crate) mod maps;

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;
use crate::presentation::render::holo_steponly;
use crate::presentation::render::render_rng;

/// The switch.
const SWITCH: &core::ffi::CStr = c"X4MP_V3_FACTION_PICTURE";
/// In line, watched.
const WATCH: u32 = 1;
/// The helper draws.
const ON: u32 = 2;
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Pictures of a player with an own company that went to the helper.
static LENT: AtomicU64 = AtomicU64::new(0);
/// Times one of our company answers was asked by the picture outside a map scene, by `Asked`.
static ASKED: [AtomicU64; Asked::COUNT] = [const { AtomicU64::new(0) }; Asked::COUNT];

/// Our own answers that depend on whose company the thread stands for (`faction_present`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Asked {
    /// "Known to" a faction.
    Known = 0,
    /// The player character's owner, for the interface.
    Owner = 1,
    /// Whether a piece of information is unlocked.
    Info = 2,
    /// The interface's hostility test.
    Hostile = 3,
    /// The relation answer of an object.
    Target = 4,
    /// Live view, by company.
    Live = 5,
}

impl Asked {
    /// The questions there are.
    const COUNT: usize = 6;
}

/// `0`, `1` or `2`; anything else is off.
fn parse(text: &[u8]) -> u32 {
    match text {
        b"1" => WATCH,
        b"2" => ON,
        _ => 0,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let read = parse(text.get(..length).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// The switch is set.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// A picture that needs the company may go to a helper: the switch is on in this step and every map scene passes our
/// entry, which can leave it to slot 10. Asked once a picture (`early::freeze`): the one after a map scene was left out
/// stays in line.
pub(crate) fn lends() -> bool {
    mode() == ON && ab::on(Change::V3FactionPicture) && holo_steponly::armed() && !maps::owed()
}

/// One such picture leaves for the helper (frame thread, `early::freeze`).
pub(crate) fn lent() {
    LENT.fetch_add(1, Relaxed);
    maps::begin();
}

/// One of our answers is asked. Counted while the watched picture is drawn outside a map scene, else nothing.
#[inline]
pub(crate) fn asked(what: Asked) {
    if mode() == WATCH && render_rng::picture_watched() {
        ASKED[what as usize].fetch_add(1, Relaxed);
    }
}

/// X4 draws a map scene now (`body`): with the watch on, its questions are its own and are not counted.
pub(crate) fn map_scene(body: impl FnOnce()) {
    let watched = mode() == WATCH && render_rng::picture_watched();
    if watched {
        render_rng::picture_watch(false);
    }
    body();
    if watched {
        render_rng::picture_watch(true);
    }
}

/// The status row's fields, only with the switch set: the mode, pictures lent, map scenes noted / drawn in slot 10 /
/// left out because the interface ran in between / without room, and the questions asked outside a map scene.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("vfp", u64::from(mode()));
    row.u64("vfp_lent", LENT.load(Relaxed));
    maps::fields(row);
    row.key("vfp_asked");
    for (i, count) in ASKED.iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_u64(count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, 0 and anything unknown are off.
    #[test]
    fn only_one_and_two_switch() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"22", b"on"].map(parse), [0, 0, WATCH, ON, 0, 0, 0]);
    }

    /// One counter for each question.
    #[test]
    fn every_question_has_its_counter() {
        assert_eq!(Asked::Live as usize + 1, Asked::COUNT);
    }
}
