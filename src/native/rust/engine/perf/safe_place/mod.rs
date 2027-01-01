//! X4's search for a safe place, one list for all questions of a step about a zone (X4MP_SAFE_POS: 0 or unset off,
//! 1 X4's own answer with ours compared beside it, 2 on).
//!
//! A script that sends a ship somewhere asks for a place near a point where the ship stands in nothing. X4 gathers,
//! for each question anew, the box and the place of everything in the zone, and then looks which of them the point
//! touches. Most of the time goes into the gathering. Here the first question of a step about a zone lets X4 gather
//! (`lists`), and the next ones of the step are answered from that list, by X4's own solver with X4's own dice
//! (`asked`): as many draws in the same order.
//!
//! What only moved or turned within the step stands in the list as it was when the list was made; when the number of
//! the zone's children has changed, the list is made anew. A place that is kept for somebody in a neighbouring zone
//! after the list was made is not in it either. So a place can differ from X4's by what happened within one step. It
//! is the same on every client: only scripts make and use lists, and they run alike everywhere, on the frame thread.
//! (Scripts spread over threads by a PC's processors would end that: this module had to go first.) Nothing is kept
//! beyond the step and nothing is written into the world: a save, a Resync and a late join need nothing. Between two
//! steps every question is X4's.
//! Every other question (a warp, a waking ship, a player) stays X4's, and so does a zone with a kept place. When
//! sectors have owners, the script of an owned sector runs on one PC alone: what it asks about a zone outside, and
//! what others ask about its sector, is X4's too (`sector_owner::safe::on_one_side`), or a list would be there on one
//! PC only.
//!
//! Its answers are a part of the simulation: a client that cannot put it in ends the session (`stations::refused`), and
//! X4MP_AB with X4MP_AB_OF=safe_pos may turn it off and on between two steps only on all clients alike (`t23`, never
//! `t23s`); the clock stays on, in two columns.
mod asked;
mod boxes;
mod lists;
mod quick;
mod sites;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_SAFE_POS";
/// That of `quick`; X4MP_SAFE_POS goes before it.
const QUICKLY: &CStr = c"X4MP_QUICK_PLACE";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 nothing, or one of the three below.
static NOW: AtomicU32 = AtomicU32::new(0);
/// Steps counted: with X4's own way, with ours (a comparing step has both).
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last step counted: a step can begin twice (`faction_present`'s look at its start, then the gate).
static LAST: AtomicU64 = AtomicU64::new(0);

/// X4 answers; ours is held against it.
const COMPARED: u32 = 1;
/// Ours is used.
const CUT: u32 = 2;
/// The clock alone.
const COUNTED: u32 = 3;
/// `quick` answers what it can,
const QUICK: u32 = 4;
/// or is held against X4's answer.
const QUICK_COMPARED: u32 = 5;

/// The switch's value of an environment text.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARED,
        b"2" => CUT,
        _ => 0,
    }
}

/// What `quick` does when its switch says `mode`.
const fn quick_of(mode: u32) -> u32 {
    match mode {
        COMPARED => QUICK_COMPARED,
        CUT => QUICK,
        _ => 0,
    }
}

/// What a step does with the switch at `mode` and the comparison in one game at `live`.
const fn now_of(mode: u32, live: bool) -> u32 {
    match (mode, live) {
        (CUT | QUICK, false) => COUNTED,
        _ => mode,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let said = |switch: &CStr| {
        let mut text = [0u8; 4];
        let used = switches::setting(switch, &mut text) as usize;
        mode_of(text.get(..used).unwrap_or(&[]))
    };
    let read = match (said(SWITCH), said(QUICKLY)) {
        (0, quickly) => quick_of(quickly),
        (lists, _) => lists,
    };
    MODE.store(read, Relaxed);
    read
}

/// What this step does (0: nothing of this module runs).
#[inline(always)]
fn now() -> u32 {
    NOW.load(Relaxed)
}

/// A number of one thread goes up: a plain store.
#[inline(always)]
fn add(number: &AtomicU64, by: u64) {
    number.store(number.load(Relaxed).wrapping_add(by), Relaxed);
}

/// Step `tick` begins (frame thread); what it does stays until its end.
pub(crate) fn step_begin(tick: u64) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    step_end();
    let change = if mode == QUICK { Change::QuickPlace } else { Change::SafePlace };
    NOW.store(if sites::install() { now_of(mode, ab::on(change)) } else { 0 }, Relaxed);
    if LAST.swap(tick, Relaxed) == tick {
        return;
    }
    if matches!(now(), COUNTED | COMPARED | QUICK_COMPARED) {
        add(&STEPS[0], 1);
    }
    if matches!(now(), CUT | COMPARED | QUICK | QUICK_COMPARED) {
        add(&STEPS[1], 1);
    }
}

/// The step is over (frame thread): its lists too, and what is asked before the next one is X4's.
pub(crate) fn step_end() {
    NOW.store(0, Relaxed);
    if let Some(x4) = sites::x4() {
        lists::forget(&x4);
    }
}

/// This client could not put it in: the others go on with ours.
pub(crate) fn refused() -> bool {
    mode() == CUT && sites::refused() != 0
}

/// X4's places back (the gate's stop).
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    sites::remove()
}

/// `name=X4's/ours` of two numbers.
fn both(row: &mut Row<'_>, name: &str, numbers: &[AtomicU64; 2]) {
    row.u64(name, numbers[0].load(Relaxed)).append_text("/").append_u64(numbers[1].load(Relaxed));
}

/// The status row's fields, only with the switch set.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("sfp", mode()).uint("sfp_sites", sites::installed()).uint("sfp_refused", sites::refused());
    both(row, "sfp_steps", &STEPS);
    asked::fields(row);
    if mode() >= QUICK {
        quick::fields(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, 0 and anything unknown are off; only 2 has an off half, which keeps the clock.
    #[test]
    fn the_switch_picks_what_a_step_does() {
        assert_eq!(
            [mode_of(b""), mode_of(b"0"), mode_of(b"1"), mode_of(b"2"), mode_of(b"22")],
            [0, 0, 1, 2, 0]
        );
        assert_eq!([now_of(1, true), now_of(1, false)], [COMPARED; 2]);
        assert_eq!([now_of(2, true), now_of(2, false)], [CUT, COUNTED]);
        assert_eq!([now_of(0, true), now_of(0, false)], [0; 2]);
        assert_eq!([now_of(QUICK, true), now_of(QUICK, false)], [QUICK, COUNTED]);
        assert_eq!([now_of(QUICK_COMPARED, false), quick_of(0)], [QUICK_COMPARED, 0]);
    }
}
