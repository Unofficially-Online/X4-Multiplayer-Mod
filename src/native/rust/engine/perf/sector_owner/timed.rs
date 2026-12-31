//! WHAT THE STEPS OF A HAND-OVER GO BY WITH, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (kits 0520 and 0521, nine jumps of a player into another PC's sector, `sown_aw_first` and `_last`): of the 1,433 steps
//! they stood before it 35 % went by with the first turn, 36 % with the people whose scripts end, 22 % with the last turn. The
//! people took 28 to 52 steps in six of them and 92 to 105 in three, with hardly anything in the line, and nothing says what
//! their owner waited for.
//! So the owner writes a line when a sector it has handed over opens: `,` and its key, then how many records its people took,
//! how many steps it was in all, and eight words: the step it began in; the steps from there until its objects were listed, its
//! first people told, its last people told, the last of them done, its last turn begun, and everybody in it (0: it opened with
//! that); and how many steps the people waited for what, nine bits each, the lowest first, as in `Waits`.
//! `sown_hs_told`, this PC's own, counts these lines.
//! AND ONE BEHIND EACH LOOK AT IT (`equal`): `'` and its key, which look it was and the step of the hand-over, then the steps from there
//! until the look began, all of it was read here, the last list of the others was here (0: none) and its owner did something about it;
//! then what he waits for next, as `Stand::note` says it, and how many ships and other things were otherwise.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::asks;

/// What a hand-over has come to, in this order.
#[derive(Clone, Copy)]
pub(super) enum Point {
    /// Its objects are listed,
    Listed,
    /// the first record of its people is told,
    FirstTold,
    /// the last one is,
    AllTold,
    /// and done.
    AllDone,
    /// Its last turn begins.
    LastTurn,
    /// Whoever waits for it is there, and it flies while all look at it.
    Flies,
}
/// How many these are.
const POINTS: usize = Point::Flies as usize + 1;

/// What the next record of its people waits for, or the last turn behind them.
#[derive(Clone, Copy)]
pub(super) enum Waits {
    /// The first turn,
    Turn,
    /// room for what their ends tell, and for whoever begins anew,
    Room,
    /// what was told before the objects were listed,
    Before,
    /// a way in the line,
    Line,
    /// the records of its people,
    People,
    /// what their ends told,
    Ends,
    /// a ship that wants to leave.
    Leaves,
}
/// How many these are,
const WAITS: usize = Waits::Leaves as usize + 1;
/// and the bits of a word each of them has.
const BITS: u32 = 9;

/// Lines in the log.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// The steps of a hand-over.
pub(super) struct Times {
    /// The one it began in.
    began: AtomicU64,
    /// Records of its people.
    records: AtomicU64,
    /// The step of each `Point`, 0: not yet.
    at: [AtomicU64; POINTS],
    /// The steps for each of `Waits`.
    waited: [AtomicU64; WAITS],
}

impl Times {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            began: AtomicU64::new(0),
            records: AtomicU64::new(0),
            at: [const { AtomicU64::new(0) }; POINTS],
            waited: [const { AtomicU64::new(0) }; WAITS],
        }
    }

    /// It begins in step `tick`.
    pub(super) fn begins(&self, tick: u64) {
        self.at.iter().chain(&self.waited).chain([&self.records]).for_each(|own| own.store(0, Relaxed));
        self.began.store(tick, Relaxed);
    }

    /// It has come to `point` in step `tick`.
    pub(super) fn comes(&self, point: Point, tick: u64) {
        self.at[point as usize].store(tick, Relaxed);
    }

    /// A record of its people is told in step `tick`, the last one or not.
    pub(super) fn tells(&self, tick: u64, is_last: bool) {
        if self.records.fetch_add(1, Relaxed) == 0 {
            self.comes(Point::FirstTold, tick);
        }
        if is_last {
            self.comes(Point::AllTold, tick);
        }
    }

    /// Its people wait for `what`, one step more.
    pub(super) fn waits(&self, what: Waits) {
        self.waited[what as usize].fetch_add(1, Relaxed);
    }

    /// The eight words of the line.
    pub(super) fn words(&self) -> [u64; asks::NAMED] {
        let began = self.began.load(Relaxed);
        let mut words = [began; asks::NAMED];
        for (word, at) in words[1..].iter_mut().zip(&self.at) {
            *word = at.load(Relaxed).saturating_sub(began);
        }
        words[POINTS + 1] = packed(core::array::from_fn(|what| self.waited[what].load(Relaxed)));
        words
    }

    /// The sector `key` opens in step `tick`: the line goes into the log.
    pub(super) fn opens(&self, key: u64, tick: u64) {
        if asks::wanted() {
            let steps = tick.saturating_sub(self.began.load(Relaxed));
            asks::of_words(b',', key, self.records.load(Relaxed) as u32, steps, self.words(), asks::NAMED);
            TOLD.fetch_add(1, Relaxed);
        }
    }
}

/// The owner of the sector `key`, handed over in step `since`, is done with the look `look` at it: see above.
pub(super) fn looked(key: u64, look: u32, since: u64, steps: [u64; 4], [what, ships, others]: [u64; 3]) {
    if asks::wanted() {
        let [from, ready, came, over] = steps;
        let words = [from, ready, came, over, what, ships, others, 0];
        asks::of_words(b'\'', key, look, since, words, asks::NAMED);
    }
}

/// `BITS` of each number, the first the lowest; one that does not fit is the highest there is.
pub(super) fn packed(numbers: [u64; WAITS]) -> u64 {
    numbers.into_iter().rev().fold(0, |word, own| word << BITS | own.min((1 << BITS) - 1))
}

/// Another session begins.
pub(super) fn forget() {
    TOLD.store(0, Relaxed);
}

/// See above.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hs_told", TOLD.load(Relaxed));
}
