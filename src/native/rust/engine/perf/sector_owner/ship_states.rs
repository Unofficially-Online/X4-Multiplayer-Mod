//! IN WHICH STATE EACH SOLID PART OF A SHIP IS, for a test's log (row 303). MEASURED (walk303-0570 and states303-0571): behind an
//! opening the body of a freighter had another shape on each PC in every posing to the end of the game, the ship lay alike, and the
//! line `R` of `loops` had one of its moving parts in another state. That line has all states of a thing in 12 bits, lights and
//! flames as well, so it says neither which part nor which state.
//!
//! So here every solid part of a ship, and what carries one, that goes from state to state is told by itself in each posing: the
//! lines `s`, each with the ships of one of 64 groups. A name there is the ship's key and three digits of the part's number, and behind
//! it are 16 bits of the state's name (`word`). A part that is on the way to another state is told a second time, a 1 far before
//! its name, with the state it goes to. A ship without a body here says nothing. This only reads, and only with `check=true`.
use x4::{Address, lockstep};

use super::{asks, loops, part_turns, pilot};

/// The lines' letter, and how many there are.
const LETTER: u8 = b's';
/// See `LETTER`.
const GROUPS: u64 = 64;
/// The bits of a part's number in its name,
const PART: u32 = 12;
/// and the one that says that the state behind it is the one the part goes to: above all bits a runtime ID and that need.
const NEXT: u64 = 1 << 60;

/// 16 bits of X4's number of a state.
pub(super) const fn word(state: u64) -> u16 {
    (state ^ state >> 16 ^ state >> 32 ^ state >> 48) as u16
}

/// What the line has of the part with the number `at` of the ship with this `key`, which is in `state` and goes to `next` (0: it is in
/// none, or goes nowhere).
pub(super) fn told(key: u64, at: usize, [state, next]: [u64; 2]) -> impl Iterator<Item = (u64, u16)> {
    let name = key << PART | at as u64 & ((1 << PART) - 1);
    let goes = (next != 0 && next != state).then(|| (NEXT | name, word(next)));
    [(name, word(state))].into_iter().chain(goes)
}

/// The lines of the live thing `own` with this `key`, if it is a ship.
pub(super) fn name(own: Address, key: u64) {
    if !pilot::is_ship(own) {
        return;
    }
    let Some(solid) = part_turns::Movers::of(own) else { return };
    asks::of_things(LETTER, GROUPS + lockstep::mix(key) % GROUPS, |write| {
        for (at, states) in loops::states(own).filter(|&(at, _)| solid.has(at)) {
            told(key, at, states).for_each(|(name, word)| write(name, word.into()));
        }
    });
}
