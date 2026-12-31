//! The path searches: how many, how dear, and with the switch at 1 how often the same one comes again. And the script
//! action "move to", which asks for most of them: how dear it is, and how much of that are its paths.
//!
//! The same question: the same two places, each with the same point in it, and the same two flags. Nearly the same:
//! the two places alone. The filters (blacklists, relations, known sectors) are no part of the question, as they are
//! asked anew at every gate: whether an answer has changed says more, and here is counted with what had changed.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, os};

use super::sites::Search;
use super::{COMPARED, add, all, now, step, tidy, way};

/// Bits set in the map when something in it has changed since it was made, with highways and without.
const CHANGED: [usize; 2] = [0xc0520, 0xc0521];
/// In a place of a path: its number, then what the point in it hangs on and the point itself.
const PLACE: usize = 0x10;
/// Bytes of a place.
const PLACE_BYTES: usize = 0x60;
/// Behind the path's places: for how many there is room (`INSIDE`: they lie in it), how many there are.
const PATH: [usize; 2] = [0x600, 0x610];
/// So many lie in the path itself.
const INSIDE: usize = 0x10;

/// Questions remembered, by a number made of each.
const REMEMBERED: usize = 2048;
/// A repeat counts for each of these that is no fewer steps than its age.
const AGES: [u64; 3] = [1, 100, 3600];

/// What X4's search is asked.
pub(super) struct Question {
    /// The map.
    pub(super) map: usize,
    /// Where the path goes.
    pub(super) out: usize,
    /// The first place.
    pub(super) from: usize,
    /// The last one.
    pub(super) to: usize,
    /// With highways (a byte).
    pub(super) highways: u64,
    /// With every place on the way (a byte): not so for the scripts' question for the jumps alone.
    pub(super) all: u64,
    /// Filters.
    pub(super) filters: [usize; 3],
}

impl Question {
    /// Put to X4.
    pub(super) fn put(&self, search: Search) -> f32 {
        let [faction, own, known] = self.filters;
        search(self.map, self.out, self.from, self.to, self.highways, self.all, faction, own, known)
    }
}

/// A question remembered.
#[derive(Clone, Copy)]
struct Known {
    /// The question's number; 0: none.
    question: u64,
    /// When it was asked last.
    step: u64,
    /// Its answer's number then.
    answer: u64,
    /// Its filters' number then.
    filters: u64,
    /// How often the map had changed.
    changes: u64,
}

/// Questions with their points; the two places alone.
static KNOWN: [Cell<[Known; REMEMBERED]>; 2] =
    [const { Cell::new([Known { question: 0, step: 0, answer: 0, filters: 0, changes: 0 }; REMEMBERED]) }; 2];
/// Changes of the map seen, with highways and without.
static CHANGES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// For the jumps alone, all others: searches, ns, the dearest one.
static ASKED: [[AtomicU64; 2]; 3] = [const { [const { AtomicU64::new(0) }; 2] }; 3];
/// Places taken out X4's way, the direct one: ns of the searches; "move to": runs, ns, ns of the searches in it, the
/// dearest one.
static WAYS: [[AtomicU64; 2]; 5] = [const { [const { AtomicU64::new(0) }; 2] }; 5];
/// The same question again, by `AGES`; ns of these searches; the two places alone; ns.
static AGAIN: [[AtomicU64; 3]; 4] = [const { [const { AtomicU64::new(0) }; 3] }; 4];
/// The answer to the same question again within the last of `AGES`: the same, another after a change of the map, with
/// other filters, with none of these.
static ANSWERS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// `words` stirred into `number`.
fn stirred(number: u64, words: &[u64]) -> u64 {
    words.iter().fold(number, |all, &word| {
        (all ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31) ^ (all >> 7)
    })
}

/// The number of the path at `out`: with the points, the places alone.
fn answer_of(out: usize, length: f32) -> [u64; 2] {
    let word = |at: usize| Address::new(out).offset(at).load_plain::<usize>();
    let first = if word(PATH[0]) == INSIDE { out } else { word(0) };
    (0..word(PATH[1])).fold([u64::from(length.to_bits()), 1], |[points, places], i| {
        let place: [u64; 10] = Address::new(first).offset(i * PLACE_BYTES + PLACE).load_plain();
        [stirred(points, &place), stirred(places, &place[..1])]
    })
}

/// The largest age `age` counts for: `AGES[i..]`.
fn first_of(age: u64) -> usize {
    AGES.iter().position(|&most| age <= most).unwrap_or(AGES.len())
}

/// `asked` goes into table `n`; `took` counts when it was known.
fn remember(n: usize, asked: Known, took: u64) {
    let at = (asked.question % REMEMBERED as u64) as usize;
    let before = KNOWN[n].at(at);
    KNOWN[n].set_at(at, asked);
    let first = first_of(asked.step.wrapping_sub(before.step));
    if before.question != asked.question || first == AGES.len() {
        return;
    }
    for (again, saved) in AGAIN[2 * n].iter().zip(&AGAIN[2 * n + 1]).skip(first) {
        add(again, 1);
        add(saved, took);
    }
    if n == 0 {
        let why = if before.answer == asked.answer {
            0
        } else if before.changes != asked.changes {
            1
        } else if before.filters != asked.filters {
            2
        } else {
            3
        };
        add(&ANSWERS[why], 1);
    }
}

/// "Move to" on the frame thread, timed.
pub(super) fn moving(own: impl FnOnce() -> usize) -> usize {
    let searched = || WAYS[0].iter().map(|ns| ns.load(Relaxed)).sum::<u64>();
    let (before, began) = (searched(), os::now_ns());
    let answer = own();
    let took = os::now_ns().saturating_sub(began);
    add(&WAYS[1][way()], 1);
    add(&WAYS[2][way()], took);
    add(&WAYS[3][way()], searched().wrapping_sub(before));
    WAYS[4][way()].fetch_max(took, Relaxed);
    answer
}

/// A search on the frame thread: X4's own, timed, and with the switch at 1 remembered.
pub(super) fn answer(search: Search, question: &Question) -> f32 {
    if now() == COMPARED {
        return remembered(search, question);
    }
    timed(search, question).0
}

/// X4's own search; its answer and its time.
fn timed(search: Search, question: &Question) -> (f32, u64) {
    tidy::begin();
    let began = os::now_ns();
    let length = question.put(search);
    let took = os::now_ns().saturating_sub(began);
    let asker = usize::from(question.all as u8 != 0);
    add(&ASKED[0][asker], 1);
    add(&ASKED[1][asker], took);
    ASKED[2][asker].fetch_max(took, Relaxed);
    add(&WAYS[0][way()], took);
    (length, took)
}

/// X4's own search, held against those remembered.
fn remembered(search: Search, question: &Question) -> f32 {
    let flags = [u64::from(question.highways as u8 != 0), u64::from(question.all as u8 != 0)];
    let place = |at: usize| Address::new(at).offset(PLACE).load_plain::<[u64; 10]>();
    let (from, to) = (place(question.from), place(question.to));
    let map = usize::from(flags[0] == 0);
    if Address::new(question.map).offset(CHANGED[map]).load_plain::<u8>() != 0 {
        add(&CHANGES[map], 1);
    }
    let (length, took) = timed(search, question);
    let [points, places] = answer_of(question.out, length);
    let known = Known {
        question: 0,
        step: step(),
        answer: points,
        filters: stirred(3, &question.filters.map(|filter| filter as u64)),
        changes: CHANGES[map].load(Relaxed),
    };
    let ends = stirred(stirred(5, &flags), &[from[0], to[0]]);
    remember(0, Known { question: stirred(stirred(ends, &from), &to), ..known }, took);
    remember(1, Known { question: ends, answer: places, ..known }, took);
    length
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    all(row, "pty_runs", &ASKED[0], 1);
    all(row, "pty_us", &ASKED[1], 1000);
    all(row, "pty_most_us", &ASKED[2], 1000);
    all(row, "pty_way_us", &WAYS[0], 1000);
    all(row, "pty_move", &WAYS[1], 1);
    all(row, "pty_move_us", &WAYS[2], 1000);
    all(row, "pty_move_path_us", &WAYS[3], 1000);
    all(row, "pty_move_most_us", &WAYS[4], 1000);
    all(row, "pty_again", &AGAIN[0], 1);
    all(row, "pty_again_us", &AGAIN[1], 1000);
    all(row, "pty_near", &AGAIN[2], 1);
    all(row, "pty_near_us", &AGAIN[3], 1000);
    all(row, "pty_answers", &ANSWERS, 1);
    all(row, "pty_changes", &CHANGES, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An age counts for its own limit and every longer one.
    #[test]
    fn an_age_counts_for_every_limit_it_is_under() {
        assert_eq!([0, 1, 2, 100, 101, 3600, 3601].map(first_of), [0, 0, 1, 1, 2, 2, 3]);
    }

    /// Each word and its place in the row make another number.
    #[test]
    fn every_word_counts() {
        let one = stirred(5, &[1, 2, 3]);
        assert!([[2, 1, 3], [1, 2, 4], [0, 2, 3]].iter().all(|words| stirred(5, words) != one));
        assert_eq!(one, stirred(stirred(5, &[1]), &[2, 3]));
    }
}
