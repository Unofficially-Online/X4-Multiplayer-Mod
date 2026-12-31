//! The owners' own work made cheaper, with the same answers (`X4MP_SECTOR_LESS`, the host's: a bit a part, unset or 0 off;
//! with a `c` behind it, `1c`, the old way runs beside the new one and is what counts, and `sown_ls_other` has the answers
//! that differ: must be none). MEASURED on kit 0491 (busy save, sectors shared by `far`): 1.84 ms a step for all of it.
//! 1, `listed`: the script a piece of news is for is found among those of its ship, not among all of the game.
//! 2, `turns`: which sectors are this PC's own, and whether one stands still, is asked of its place in the plan alone, not of
//!    all the places.
//! 4, `one_sum`: a package of a sector's or a ship's state has one quick sum behind it instead of some two hundred
//!    SHA-256. Not compared: with the `c` it has the old ones.
//! 8, `local`: the way up from an object to its sector reads each object once, not twice, and asks once a session where X4's
//!    functions of a sector are.
//! 16, `struck`: what is in a ship that leaves a sector is found out of a byte a place of the list `attention` has, not out of
//!    the list itself (a megabyte and a half). MEASURED on kit 0498: 0.07 ms a step in the function that has this look, for
//!    0.35 ships a step; how much of it is the look: INFERENCE, nearly all.
//! 32, `computers`: whether a player's ship flies on its autopilot, and their throttle, is read where the slot's words are kept,
//!    and X4's own player is not changed for it. That change waits for the paths looked for beside the scripts. MEASURED on kit 0563
//!    (ms-n-apart-1-main): 1.5 to 1.7 ms a step for 2.1 such questions on the PC of a player whose autopilot flies, while it flies.
//! `sown_ls_answers` counts the questions each part answered itself (compared: answered as well), so that a part that is on
//! and is never asked shows: `part:questions`. Of 2 and 8, which are asked all the time, only those of every 64th step.
//! Nothing here changes what is told, or when. `X4MP_AB` with `X4MP_AB_OF=sector_less` turns the parts off and on between
//! two steps of one game.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, net};

use super::events::count;
use super::{listed, one_sum};
use crate::perf::ab::{self, Change};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_LESS";
/// The parts there are.
const ALL: u32 = Part::News as u32
    | Part::Plan as u32
    | Part::Sums as u32
    | Part::Climb as u32
    | Part::Marks as u32
    | Part::Words as u32;
/// Beside the parts: they are compared.
const COMPARES: u32 = 1 << 16;

/// The parts, by their bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Part {
    /// See 1 in the head.
    News = 1,
    /// See 2.
    Plan = 2,
    /// See 4.
    Sums = 4,
    /// See 8.
    Climb = 8,
    /// See 16.
    Marks = 16,
    /// See 32.
    Words = 32,
}

/// The switch, as `parse` reads it.
static MODE: AtomicU32 = AtomicU32::new(0);
/// Answers of the new way that were not the old one's: must be none.
static OTHER: AtomicU64 = AtomicU64::new(0);
/// Times a part went the new way by `is_in`: ships that left a sector with an owner, and what is in them was found by the marks.
static BY_MARKS: AtomicU64 = AtomicU64::new(0);

/// The parts that answer questions, by the place in `ANSWERS`.
const ANSWERING: [Part; 5] = [Part::News, Part::Plan, Part::Climb, Part::Marks, Part::Words];
/// How many each answered.
static ANSWERS: [AtomicU64; ANSWERING.len()] = [const { AtomicU64::new(0) }; ANSWERING.len()];
/// Of the parts that are asked all the time the questions of every so manieth step are counted.
const EVERY: u64 = 64;

/// `part` answers a question in step `tick`: whether that is counted.
pub(super) const fn is_counted(part: Part, tick: u64) -> bool {
    matches!(part, Part::News | Part::Marks | Part::Words) || tick.is_multiple_of(EVERY)
}

/// `part` answers a question.
#[inline]
fn count_answer(part: Part) {
    if is_counted(part, gate::tick())
        && let Some(place) = ANSWERING.iter().position(|&own| own == part)
    {
        count(&ANSWERS[place]);
    }
}

/// `text`: the parts in decimal, and a `c` behind them when they are compared. Anything else is off.
pub(super) fn parse(text: &[u8]) -> u32 {
    let (digits, compares) = match text {
        [rest @ .., b'c'] => (rest, COMPARES),
        _ => (text, 0),
    };
    match super::plan::number(digits) {
        Some(parts @ 1..) if digits.len() <= 3 => (parts as u32 & ALL) | compares,
        _ => 0,
    }
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    MODE.store(parse(text.get(..length).unwrap_or(&[])), Relaxed);
    OTHER.store(0, Relaxed);
    BY_MARKS.store(0, Relaxed);
    ANSWERS.iter().for_each(|own| own.store(0, Relaxed));
    listed::forget();
    one_sum::forget();
}

/// What this PC tells now has a quick sum. Every PC reads both kinds.
pub(crate) fn has_quick_sums() -> bool {
    let mode = MODE.load(Relaxed);
    mode & Part::Sums as u32 != 0 && mode & COMPARES == 0 && ab::on(Change::SectorLess)
}

/// The answer to a question `part` makes cheaper.
#[inline]
pub(super) fn answer<T: PartialEq>(part: Part, new: impl FnOnce() -> T, old: impl FnOnce() -> T) -> T {
    let mode = MODE.load(Relaxed);
    if mode & part as u32 == 0 || !ab::on(Change::SectorLess) {
        return old();
    }
    count_answer(part);
    if mode & COMPARES == 0 {
        return new();
    }
    let (new, old) = (new(), old());
    if new != old {
        count(&OTHER);
    }
    old
}

/// The old way runs beside the new one.
pub(super) fn compares() -> bool {
    MODE.load(Relaxed) & COMPARES != 0
}

/// Whether `part` goes the new way now. Compared, it goes the old one (`compare`).
pub(super) fn is_in(part: Part) -> bool {
    let mode = MODE.load(Relaxed);
    let goes = mode & part as u32 != 0 && mode & COMPARES == 0 && ab::on(Change::SectorLess);
    BY_MARKS.fetch_add(goes.into(), Relaxed);
    if goes {
        count_answer(part);
    }
    goes
}

/// Only where `part` is compared: whether both ways say the same.
pub(super) fn compare<T: PartialEq>(part: Part, new: impl FnOnce() -> T, old: impl FnOnce() -> T) {
    if compares() {
        answer(part, new, old);
    }
}

/// The part of the `PERF_NEWER` row, in that of `attention`.
pub(super) fn more_fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode & ALL != 0 {
        row.key("sown_ls_answers");
        for (place, (&part, own)) in ANSWERING.iter().zip(&ANSWERS).enumerate() {
            if place != 0 {
                row.append_char(b',');
            }
            row.append_uint(part as u32).append_char(b':').append_u64(own.load(Relaxed));
        }
    }
    if mode & Part::Marks as u32 != 0 {
        row.u64("sown_ls_by_marks", BY_MARKS.load(Relaxed));
    }
    if mode & Part::News as u32 != 0 {
        listed::more_fields(row);
    }
}

/// Add this file's counters to their row: each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == 0 {
        return;
    }
    row.uint("sown_ls", mode & ALL).uint("sown_ls_compares", u32::from(mode & COMPARES != 0));
    row.u64("sown_ls_other", OTHER.load(Relaxed));
    one_sum::fields(row);
    listed::fields(row);
}
