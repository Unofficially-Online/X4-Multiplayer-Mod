//! What the scripts every PC runs asked about people, the last of it kept in memory: a witness, it changes no answer.
//!
//! In s1-0550h-07-battle3 (three players) one PC's scripts asked for a room and a working place once more than the others',
//! and for a person once less, in some sixty steps; nine steps later the shared numbers were otherwise and the game had parted.
//! The numbers of `perf/sector_owner` said that and in which minute, but not of whom, nor which script: each is one chain
//! through all answers. A test's log names every question (`asks`), and with it the same line played another game.
//!
//! So the questions about a person, a way for one, a free place and the rooms of a ship are kept here in every game, with
//! what was answered and the script that asked. Nothing goes to the log while the game is in step: a desync writes those
//! around its first unlike step (`DESYNC_PEOPLE_ASK`). The first one that is not in both logs names the person.
use x4::c::c_char;
use x4::{Row, gate};

use super::ring::{NAME, printable};
use super::rows::Rows;
use crate::determinism::scripts::md::script_rng;

/// About a person, or one that is near a player: which property (`of` the person, `more` where everybody has it).
pub(crate) const PERSON: u64 = 1;
/// Whether there is a way for a person, or how a lift stands (`of` the question's number); with `question` `BY_THIS_FLOOR` the first
/// by this PC's X4 alone (`of` the person, `more` what the way ends in).
pub(crate) const WAY: u64 = 2;
/// See `WAY`.
pub(crate) const BY_THIS_FLOOR: u64 = 1;
/// How many are at a place (`of` its room or ship, `question` which place).
pub(crate) const PLACE: u64 = 3;
/// The rooms or places a search goes through (`of` the first, `question` how many).
pub(crate) const ROOMS: u64 = 4;
/// The nearest rock with ore (`of` the rock, `question` how many records have some and how far X4 was to look, `answer` one number
/// of those records; `perf/sector_owner/ores`).
pub(crate) const ORE: u64 = 5;

/// The words of a name.
const NAME_WORDS: usize = NAME / size_of::<u64>();
/// The step, the kind, of whom, what, the answer, one more number, whose script it is, and its name.
const WORDS: usize = 7 + NAME_WORDS;
/// How many are kept: about five are given a step beside a player's people.
const KEPT_ROWS: usize = 4096;

/// The questions.
static KEPT: Rows<WORDS, KEPT_ROWS> = Rows::new();

/// A new session.
pub(super) fn forget() {
    KEPT.forget();
}

/// A script every PC runs has asked something of this `kind` in this step.
pub(crate) fn asked(kind: u64, of: u64, question: u64, answer: u64, more: u64) {
    let running = script_rng::running_as();
    let name = running.map_or([0; NAME], |(_, name)| core::array::from_fn(|n| name[n]));
    keep([gate::tick(), kind, of, question, answer, more, running.map_or(0, |(owner, _)| owner)], name);
}

/// One more question: what is said of it, and the name.
fn keep(said: [u64; WORDS - NAME_WORDS], name: [c_char; NAME]) {
    let mut words = [0; WORDS];
    words[..WORDS - NAME_WORDS].copy_from_slice(&said);
    words[WORDS - NAME_WORDS..].copy_from_slice(&packed(name));
    KEPT.keep(words);
}

/// A name in words.
fn packed(name: [c_char; NAME]) -> [u64; NAME_WORDS] {
    let byte = |n: usize| u64::from(name[n] as u8);
    core::array::from_fn(|word| (0..8).fold(0, |all, at| all | byte(word * 8 + at) << (8 * at)))
}

/// The name again.
fn unpacked(words: &[u64]) -> [c_char; NAME] {
    core::array::from_fn(|n| (words[n / 8] >> (8 * (n % 8))) as u8 as c_char)
}

/// How many there were in this session, in the status line.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("ta_people", KEPT.given());
}

/// Question number `n` as text; false: there is none, or it is no longer kept.
pub(super) fn write(n: u64, row: &mut Row<'_>) -> bool {
    let Some(words) = KEPT.read(n) else { return false };
    let [tick, kind, of, question, answer, more, owner, ..] = words;
    row.u64("tick", tick).u64("kind", kind).hex64("of", of).hex_u64("question", question);
    row.hex_u64("answer", answer).hex_u64("more", more).hex64("owner", owner);
    let (name, length) = printable(&unpacked(&words[WORDS - NAME_WORDS..]));
    if length == 0 {
        row.text("name", "-");
    } else {
        row.chars("name", &name[..length]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question is written as it was asked while it is kept, and a new session has none.
    #[test]
    fn a_question_is_written_while_it_is_kept() {
        forget();
        let mut out = [0u8; 512];
        assert!(!write(1, &mut Row::begin(&mut out)));
        keep([4990, PERSON, 0x92dd4, 0x35, 7, 0xabc, 0], [0; NAME]);
        assert!(write(1, &mut Row::begin(&mut out)));
        let part = b"tick=4990 kind=1 of=0000000000092dd4 question=35 answer=7 more=abc owner=0000000000000000 name=-";
        assert!(out.windows(part.len()).any(|own| own == part));
        (0..KEPT_ROWS).for_each(|n| keep([4991, PLACE, n as u64, 0, 0, 0, 0], [0; NAME]));
        assert!(!write(1, &mut Row::begin(&mut out)));
        assert!(write(KEPT_ROWS as u64 + 1, &mut Row::begin(&mut out)));
        forget();
        assert!(!write(2, &mut Row::begin(&mut out)));
    }

    /// A name comes out of the words as it went in.
    #[test]
    fn a_name_is_the_same_again() {
        let mut name = [0; NAME];
        (0..NAME - 3).for_each(|n| name[n] = (b'a' + (n % 26) as u8) as c_char);
        assert_eq!(unpacked(&packed(name)), name);
    }
}
