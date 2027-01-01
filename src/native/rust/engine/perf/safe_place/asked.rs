//! One question of a script for a safe place, answered by X4's own search with a list that is there already.
//!
//! X4's search has a door for a list that is handed in: it then gathers nothing, draws the direction from the
//! thread's random word as ever and solves. When nothing in the list can touch the place asked for, X4 is handed an
//! empty one: its solver returns the place as it is. Else it gets a copy without the asker, in X4's own order; the
//! solver moves the entries of its list about.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::Word;
use x4::math::lrintf;
use x4::{Address, Global, Row, os, tls};

use super::boxes::{self, Block, FLOATS};
use super::lists::{self, MADE};
use super::sites::{Search, X4};
use super::{COMPARED, COUNTED, CUT, QUICK, QUICK_COMPARED, add, both, now, quick};
use crate::perf::sector_owner::safe::on_one_side;

/// `Question::more`: a second place the thing comes from (0: none).
const COMES_FROM: usize = 0;
/// The asker's size.
pub(super) const SIZE: usize = 1;
/// The asker (0: nobody).
pub(super) const ASKER: usize = 2;
/// The direction to push to (0: drawn).
pub(super) const DIRECTION: usize = 6;
/// Some things get a wider box.
pub(super) const WIDER: usize = 8;
/// Ships get a second box added to theirs.
pub(super) const JOINED: usize = 9;
/// The shorter one of a zone's two lists of still boxes.
pub(super) const SHORTER: usize = 10;
/// Places kept for somebody count.
pub(super) const KEPT: usize = 11;
/// The asker's own kept place.
pub(super) const OWN_PLACE: usize = 12;
/// A filter for the things.
const FILTER: usize = 13;
/// The things of the view cache.
const VIEW: usize = 14;
/// The time (the bits of a double).
pub(super) const TIME: usize = 15;
/// A random word of the caller's own.
const WORD: usize = 16;

/// Boxes that can be handed to X4 as a copy.
const ROOM: usize = 2048;
/// Nanoseconds of a microsecond.
const MICRO: u64 = 1000;

/// What X4's search is asked.
#[derive(Clone, Copy)]
pub(super) struct Question {
    /// The zone.
    pub(super) zone: usize,
    /// Where the answer goes: four floats.
    pub(super) out: usize,
    /// A list handed in, and something to add to it; 0: X4 gathers one.
    pub(super) listed: usize,
    /// The place asked for: four floats.
    pub(super) from: usize,
    /// The rest, as it stands on the stack.
    pub(super) more: [u64; 17],
}

impl Question {
    /// Put to X4.
    #[rustfmt::skip]
    pub(super) fn put(&self, search: Search) -> usize {
        let [a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21] = self.more;
        search(
            self.zone, self.out, self.listed, self.from,
            a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21,
        )
    }

    /// One the lists can serve: X4 gathers everything itself, at the step's own things, with the thread's own word.
    pub(super) fn is_plain(&self) -> bool {
        self.listed == 0
            && [COMES_FROM, FILTER, WORD].iter().all(|&at| self.more[at] == 0)
            && !self.flag(VIEW)
    }

    /// The flag at `at`: one byte, the rest of its place on the stack is whatever stood there.
    pub(super) fn flag(&self, at: usize) -> bool {
        self.more[at] & 0xff != 0
    }
}

/// The copy X4 gets.
static COPY: Global<[Block; ROOM]> = Global::new([[0.0; FLOATS]; ROOM]);
/// The vector that names it: begin, end, end of the room.
static VECTOR: Global<[usize; 3]> = Global::new([0; 3]);
/// What X4 is handed: the vector, and nothing to add.
static HANDED: Global<[usize; 2]> = Global::new([0; 2]);
/// Our answer beside X4's.
static BESIDE: Global<[f32; 4]> = Global::new([0.0; 4]);
/// A question is being answered: one inside it is X4's.
static BUSY: AtomicU32 = AtomicU32::new(0);

/// Questions, their time in ns, the dearest one: X4's own, ours.
static ASKED: [[AtomicU64; 2]; 3] = [const { [const { AtomicU64::new(0) }; 2] }; 3];
/// Ours: from a list that was there, of all: with nothing that can touch the place.
static OURS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Left to X4: asked in another way, a place is kept in the zone, nothing but the asker there, too many boxes, a zone
/// on the other side of the border of a sector with an owner.
static LEFT: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// Answers that are not X4's: from a list made for this very question (must be 0), from one that was there.
static DIFFER: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The largest distance between them on one axis, mm; answers after which the random word was not X4's (must be 0).
static APART: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Compared, and left to X4: it moved the place, so an answer of ours would have been wrong; it left it as it was.
static HELD_BACK: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Ours: the answer's place and whether the list was made for this question; `None`: nothing was done, X4's.
fn ours(x4: &X4, question: &Question) -> Option<(usize, bool)> {
    let left = |why: usize| {
        add(&LEFT[why], 1);
        None
    };
    if !question.is_plain() {
        return left(0);
    }
    if !on_one_side(question.zone) {
        return left(4); // a list made here would not be there on the other PCs
    }
    if question.flag(KEPT) && lists::kept(question.zone) != 0 {
        return left(1);
    }
    let (list, fresh) = lists::of(x4, question)?;
    let gone = lists::outsiders(x4, &list, question.more[ASKER] as usize);
    if list.own == gone.iter().flatten().count() {
        return left(2); // X4 answers such a question without its dice
    }
    let [x, y, z, _] = Address::new(question.from).load_plain::<[f32; 4]>();
    let size = f32::from_bits(question.more[SIZE] as u32);
    let count = list.boxes();
    let clear = (0..count)
        .filter(|&i| Some(i) != gone[0] && Some(i) != gone[1])
        .all(|i| !boxes::touches(&list.at(i), [x, y, z], size));
    if clear {
        VECTOR.set([0; 3]);
    } else if count > ROOM {
        return left(3);
    } else {
        (0..list.own).for_each(|i| COPY.set_at(i, list.at(i)));
        let kept = boxes::take_out(list.own, gone, |gap, last| COPY.set_at(gap, COPY.at(last)));
        (list.own..count).enumerate().for_each(|(i, still)| COPY.set_at(kept + i, list.at(still)));
        let begin = COPY.as_ptr() as usize;
        let end = begin + (kept + count - list.own) * boxes::BYTES;
        VECTOR.set([begin, end, end]);
    }
    HANDED.set([VECTOR.as_ptr() as usize, 0]);
    add(&OURS[0], u64::from(!fresh));
    add(&OURS[1], u64::from(clear));
    Some((Question { listed: HANDED.as_ptr() as usize, ..*question }.put(x4.search), fresh))
}

/// X4's answer to `question` when nothing reaches its place: its solver gets an empty list, and its dice are thrown as ever.
pub(super) fn untouched(x4: &X4, question: &Question) -> usize {
    VECTOR.set([0; 3]);
    HANDED.set([VECTOR.as_ptr() as usize, 0]);
    Question { listed: HANDED.as_ptr() as usize, ..*question }.put(x4.search)
}

/// Our answer beside X4's, `ours`: the random word goes back in between; X4's answer counts.
fn compare(
    x4: &X4,
    question: &Question,
    ours: impl FnOnce(&X4, &Question) -> Option<(usize, bool)>,
) -> usize {
    let Some(random) = Word::<u64>::at(tls::random_word_address()) else { return question.put(x4.search) };
    let word = random.get();
    let from = Address::new(question.from).load_plain::<[f32; 4]>(); // the answer may go to the same place
    let mine = timed(1, || ours(x4, &Question { out: BESIDE.as_ptr() as usize, ..*question }))
        .map(|(_, fresh)| fresh);
    let after = random.get();
    random.set(word);
    let answer = timed(0, || question.put(x4.search));
    let x4s = Address::new(question.out).load_plain::<[f32; 4]>();
    if mine.is_none() {
        let stayed = (0..3).all(|axis| x4s[axis].to_bits() == from[axis].to_bits());
        add(&HELD_BACK[usize::from(stayed)], 1);
    }
    if let Some(fresh) = mine {
        let beside = BESIDE.get();
        if (0..3).any(|axis| x4s[axis].to_bits() != beside[axis].to_bits()) {
            add(&DIFFER[usize::from(!fresh)], 1);
            let apart = (0..3).map(|axis| (x4s[axis] - beside[axis]).max(beside[axis] - x4s[axis]));
            let apart = lrintf((apart.fold(0.0, f32::max) * 1000.0).min(2.0e9));
            APART[0].fetch_max(u64::from(apart.unsigned_abs()), Relaxed);
        }
        add(&APART[1], u64::from(random.get() != after));
    }
    answer
}

/// `body` with its time in `column`.
fn timed<R>(column: usize, body: impl FnOnce() -> R) -> R {
    let began = os::now_ns();
    let answer = body();
    let took = os::now_ns().saturating_sub(began);
    add(&ASKED[0][column], 1);
    add(&ASKED[1][column], took);
    ASKED[2][column].fetch_max(took, Relaxed);
    answer
}

/// A script's question on the frame thread, in a step where this module does something.
pub(super) fn answer(x4: &X4, question: &Question) -> usize {
    if BUSY.swap(1, Relaxed) != 0 {
        return question.put(x4.search);
    }
    let answer = match now() {
        COUNTED => timed(0, || question.put(x4.search)),
        CUT => timed(1, || ours(x4, question).map_or_else(|| question.put(x4.search), |(answer, _)| answer)),
        COMPARED => compare(x4, question, ours),
        QUICK => timed(1, || quick::answer(x4, question).unwrap_or_else(|| question.put(x4.search))),
        QUICK_COMPARED => {
            compare(x4, question, |x4, question| quick::answer(x4, question).map(|answer| (answer, true)))
        }
        _ => question.put(x4.search),
    };
    BUSY.store(0, Relaxed);
    answer
}

/// The row's part: questions, microseconds and the dearest one for X4's own way and ours, then the counters.
pub(super) fn fields(row: &mut Row<'_>) {
    let micros = |numbers: &[AtomicU64; 2]| [0, 1].map(|i| AtomicU64::new(numbers[i].load(Relaxed) / MICRO));
    both(row, "sfp_runs", &ASKED[0]);
    both(row, "sfp_us", &micros(&ASKED[1]));
    both(row, "sfp_most_us", &micros(&ASKED[2]));
    let mut all = |names: &[&str], numbers: &[AtomicU64]| {
        for (name, number) in names.iter().zip(numbers) {
            row.u64(name, number.load(Relaxed));
        }
    };
    all(&["sfp_again", "sfp_clear"], &OURS);
    all(&["sfp_lists", "sfp_things", "sfp_boxes", "sfp_held", "sfp_full"], &MADE);
    all(&["sfp_odd", "sfp_kept", "sfp_alone", "sfp_large", "sfp_border"], &LEFT);
    all(&["sfp_differ_new", "sfp_differ_again"], &DIFFER);
    all(&["sfp_apart_mm", "sfp_dice"], &APART);
    all(&["sfp_left_moved", "sfp_left_stayed"], &HELD_BACK);
}
