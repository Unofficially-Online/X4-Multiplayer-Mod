//! What goes together, when it does, and that every PC does it in the order it was told.
extern crate std;
use core::cell::{Cell, RefCell};
use std::{boxed::Box, vec, vec::Vec};

use super::lots::{BYTES, FEWEST};
use super::passing::World;
use super::passing_tests::Nobody;
use super::records::{self, DEATH, LOT, NEWS, PIECE, Queue, Record, STANDING, TURN};
use super::{lots, pieces};

/// So many wait here before some go together.
const MOST: usize = 32;
/// A sector whose turn waits, and a ship in it.
const SECTOR: u64 = 0x100;

/// A world where every key is an object, and those below `SECTOR + 0x100` lie in the sector.
struct Things;

impl World for Things {
    fn is_here(&self, _: u64) -> bool {
        true
    }

    fn lies_in(&self, key: u64, home: u64) -> bool {
        key == home || home == SECTOR && (SECTOR..SECTOR + 0x100).contains(&key)
    }
}

/// The record of `kind` with this first number.
fn record(kind: u8, first: u64) -> Record {
    Record { kind, numbers: [first, 0, 0, 0, 0, 0, 0, 0] }
}

/// A line with its lane: what was sent, and up to which number every PC has it.
struct Line {
    queue: Box<Queue>,
    sent: RefCell<Vec<(u64, Vec<u8>)>>,
    held: Cell<u64>,
    numbers: Cell<u64>,
}

impl Line {
    /// One with `told` in it, the first in step 1, each next one a step later.
    fn new(told: &[Record]) -> Self {
        let queue = Box::new(Queue::new());
        assert!(told.iter().zip(1..).all(|(&record, tick)| queue.add(record, tick)));
        Self { queue, sent: RefCell::default(), held: Cell::new(0), numbers: Cell::new(1000) }
    }

    fn is_held(&self, record: &Record) -> bool {
        !pieces::has_one(record.kind) || record.numbers[0] <= self.held.get()
    }

    /// The next become a lot; how many.
    fn gather(&self, world: &impl World) -> usize {
        let send = |write: &dyn Fn(&mut [u8]) -> Option<usize>| {
            let mut piece = vec![0; BYTES];
            let bytes = write(&mut piece)?;
            piece.truncate(bytes);
            let number = self.numbers.get() + 1;
            self.numbers.set(number);
            self.sent.borrow_mut().push((number, piece));
            Some(record(LOT, number))
        };
        self.queue.gather(MOST, world, |record| self.is_held(record), send)
    }

    /// What the next message of so many bytes says, a lot as what is in it; every PC does it.
    fn goes(&self, bytes: usize, world: &impl World) -> Vec<Record> {
        let mut message = vec![0; bytes];
        let length = self.queue.message(&mut message, world, |record| self.is_held(record), |_, _| ());
        let mut done = Vec::new();
        for record in records::read(&message[..length]).expect("whole") {
            if record.kind == LOT {
                let sent = self.sent.borrow();
                let (_, piece) =
                    sent.iter().find(|(number, _)| *number == record.numbers[0]).expect("it was sent");
                done.extend(records::read(piece).expect("whole"));
            } else {
                done.push(record);
            }
        }
        done.iter().for_each(|record| assert!(self.queue.done(record)));
        done
    }
}

/// So many deaths, none about the same ship.
fn deaths(first: u64, many: u64) -> Vec<Record> {
    (first..first + many).map(|ship| record(DEATH, ship)).collect()
}

/// Few go one by one. Many go together: they stay in the line until every PC has them, and nothing behind them goes before.
#[test]
fn many_go_together_and_keep_their_place() {
    assert_eq!(Line::new(&deaths(1, MOST as u64 - 1)).gather(&Nobody), 0);
    let told = deaths(1, 40);
    let line = Line::new(&told);
    assert_eq!(line.gather(&Nobody), told.len());
    assert!(
        line.goes(240, &Nobody).is_empty() && line.goes(240, &Nobody).is_empty() && line.queue.is_stuck()
    );
    assert!(line.queue.has(3) && !line.queue.are_done_to(1));
    line.held.set(1001);
    assert_eq!(line.goes(240, &Nobody), told);
    assert!(!line.queue.is_stuck() && line.queue.are_done_to(u64::MAX) && !line.queue.has(3));
}

/// A message that is thrown away takes what it had with it, and nothing else waits for that.
#[test]
fn a_message_that_is_thrown_away_holds_up_nothing() {
    let told = deaths(1, 40);
    let line = Line::new(&told);
    let send = || {
        let mut message = [0; 13];
        let length = line.queue.message(&mut message, &Nobody, |_| true, |_, _| ());
        records::read(&message[..length]).expect("whole").collect::<Vec<_>>()
    };
    let (first, thrown) = (send(), send());
    assert!(!first.is_empty() && !thrown.is_empty());
    assert_eq!([line.queue.drop_last(), line.queue.drop_last()], [thrown.len(), 0]);
    first.iter().for_each(|record| assert!(line.queue.done(record)));
    let rest = &told[first.len() + thrown.len()..];
    let mut heard = Vec::new();
    while heard.len() < rest.len() {
        let more = line.goes(240, &Nobody);
        assert!(!more.is_empty());
        heard.extend(more);
    }
    assert_eq!(heard, rest);
    assert!(line.queue.are_done_to(u64::MAX));
}

/// What the hits leave room for is what goes next: the oldest, or the name of its lot, which is as old.
#[test]
fn the_next_is_the_oldest_or_its_lot() {
    assert_eq!(Line::new(&[]).queue.next(), None);
    let mut told = deaths(1, 40);
    told[0] = record(TURN, 7);
    let line = Line::new(&told);
    assert_eq!(line.queue.next(), Some((told[0], 1)));
    assert!(!line.queue.has_lot());
    line.held.set(1001);
    assert!(line.gather(&Nobody) >= FEWEST);
    assert!(line.queue.has_lot(), "behind the turn");
    assert_eq!(line.queue.next(), Some((told[0], 1)));
    assert_eq!(line.goes(6, &Nobody), told[..1]);
    assert_eq!(line.queue.next(), Some((record(LOT, 1001), 2)));
    // In so little room a whole lot goes.
    assert!(line.goes(6, &Nobody).len() >= FEWEST);
}

/// Some forty records that wait together are worth a hit sooner than one is.
#[test]
fn a_lot_waits_for_the_hits_less_than_a_single_record() {
    let first = |most, with_lot| (0..100).find(|&steps| lots::waits_too_long(most, steps, with_lot));
    assert_eq!([first(10, true), first(10, false)], [Some(10), Some(30)]);
    assert_eq!([first(0, true), first(0, false)], [None; 2], "switched off");
}

/// A ship whose piece every PC has goes with the others, and counts for more than one.
#[test]
fn a_ship_goes_with_the_others_once_its_piece_is_there() {
    let mut told = deaths(1, 50);
    told[5] = record(PIECE, 900);
    let line = Line::new(&told);
    line.held.set(1000);
    let many = line.gather(&Nobody);
    assert!((MOST..told.len()).contains(&many));
    assert!(line.goes(240, &Nobody).is_empty());
    line.held.set(1001);
    assert_eq!(line.goes(240, &Nobody), told);
}

/// One whose piece is still on its way is in no lot: the others go by it in lots, and it comes when its piece is there.
#[test]
fn no_lot_waits_for_a_ship() {
    let mut told = deaths(SECTOR + 0x100, 43);
    let mut ship = record(PIECE, 2000);
    ship.numbers[pieces::KEY] = SECTOR + 1;
    told[3] = ship;
    let line = Line::new(&told);
    let mut heard = Vec::new();
    for step in 0..6 {
        line.held.set(line.numbers.get());
        heard.extend(line.goes(40, &Things));
        assert!(step != 0 || heard.len() < 20);
        line.gather(&Things);
    }
    let others = || told.iter().copied().filter(|&own| own != ship);
    assert!(heard.iter().copied().eq(others()), "{}", heard.len());
    line.held.set(2000);
    assert_eq!(line.goes(40, &Things), [ship]);
}

/// A turn is in no lot. While its piece is on its way, those that may go by it go together, before it; what is in its sector
/// stays behind it.
#[test]
fn what_goes_by_a_turn_goes_together() {
    let mut turn = record(TURN, 2000);
    turn.numbers[pieces::KEY] = SECTOR;
    let (inside, others) = (deaths(SECTOR + 1, 3), deaths(SECTOR + 0x100, 50));
    let told: Vec<_> =
        [turn].into_iter().chain(inside.iter().copied()).chain(others.iter().copied()).collect();
    let line = Line::new(&told);
    assert_eq!(line.gather(&Things), others.len());
    line.held.set(1001);
    let mut heard = line.goes(240, &Things);
    assert!(heard.len() >= others.len());
    line.held.set(2000);
    while heard.len() < told.len() {
        heard.extend(line.goes(240, &Things));
    }
    let [turn_at, inside_at] =
        [turn, inside[0]].map(|own| heard.iter().position(|&heard| heard == own).unwrap());
    assert!(turn_at >= MOST && inside_at > turn_at);
    let is_other = |record: &Record| others.contains(record);
    assert!(heard.iter().copied().filter(is_other).eq(others.iter().copied()));
}

/// However the lane goes, and however much is told: everything is done once, in the order it was told, and a line that grows
/// faster than its messages does not stay long.
#[test]
fn a_flood_keeps_its_order() {
    let line = Line::new(&[]);
    let (mut told, mut heard, mut longest) = (Vec::new(), Vec::new(), 0);
    for tick in 1..=600u64 {
        // Four a step, and a message with room for two of them.
        for own in 0..if tick <= 500 { 4 } else { 0 } {
            let standing = record(STANDING, tick * 10 + own);
            assert!(line.queue.add(standing, tick));
            told.push((standing, tick));
        }
        // A piece is with everybody after eleven steps.
        if tick % 11 == 0 {
            line.held.set(line.numbers.get());
        }
        for own in line.goes(12, &Nobody) {
            longest = longest.max(tick - told[heard.len()].1);
            heard.push(own);
        }
        line.gather(&Nobody);
    }
    assert!(heard.iter().copied().eq(told.iter().map(|&(own, _)| own)));
    assert!(longest <= 40, "{longest}");
}

/// A lot goes in each step, however many steps one takes to everybody and back. An owner tells 14 records in a step, for a
/// while 40: that is told soon after, and nothing stands in the line for long.
#[test]
fn a_lot_goes_in_each_step() {
    let line = Line::new(&[]);
    // The number of the last lot that was sent in each step.
    let (mut last, mut told, mut heard, mut longest) = (vec![1000], Vec::new(), 0, [0; 2]);
    for tick in 1..=900u64 {
        let is_much = (300..340).contains(&tick);
        for own in 0..if is_much { 40 } else { 14 } {
            let standing = record(STANDING, tick * 100 + own);
            assert!(line.queue.add(standing, tick));
            told.push((standing, tick));
        }
        line.held.set(last[last.len().saturating_sub(9)]);
        for own in line.goes(40, &Nobody) {
            assert_eq!(own, told[heard].0);
            let longest = &mut longest[usize::from((300..380).contains(&told[heard].1))];
            *longest = (*longest).max(tick - told[heard].1);
            heard += 1;
        }
        line.gather(&Nobody);
        last.push(line.numbers.get());
    }
    assert!(longest[0] <= 14 && longest[1] <= 30, "{longest:?}");
}

/// News is not cut in two by a lot. What goes one by one can cut it, and that is known until its last part went.
#[test]
fn news_stays_whole_in_a_lot() {
    let told: Vec<_> = (0..100).map(|i| record(NEWS[usize::from(i % 5 == 4)], i)).collect();
    let line = Line::new(&told);
    assert_eq!(line.gather(&Nobody), 80, "of the 84 it has room for");
    line.held.set(1001);
    assert_eq!(line.goes(6, &Nobody).len(), 80);
    assert!(!line.queue.is_cut());
    for i in 80..100 {
        assert_eq!(line.goes(6, &Nobody), [told[i]]);
        assert_eq!(line.queue.is_cut(), i % 5 != 4);
    }
    // One that is longer than any lot goes in several.
    let long: Vec<_> = (0..lots::MOST as u64 + 6).map(|i| record(NEWS[0], i)).collect();
    assert_eq!(Line::new(&long).gather(&Nobody), lots::MOST);
}

/// What a step does of a lot is not much: a ship is worth a dozen others, a turn or a sector handed over is a step's work.
#[test]
fn a_lot_is_no_more_than_a_step_takes() {
    assert_eq!(lots::weight(TURN), None);
    assert_eq!(lots::weight(records::HANDED), None);
    assert!(lots::weight(PIECE) > lots::weight(records::TAKEN) && lots::weight(DEATH) == Some(1));
    let is_free = |kind: &u8| lots::weight(*kind) == Some(0);
    assert_eq!((0..=u8::MAX).filter(is_free).collect::<Vec<_>>(), [NEWS[0]]);
    assert!((0..=u8::MAX).filter_map(lots::weight).all(|own| own <= MOST));
}

/// Sixteen pieces of news go in one lot, however many parts each has, and a last part more does not.
#[test]
fn news_goes_by_its_pieces() {
    let news = |parts: u64| (0..parts).map(move |i| record(NEWS[usize::from(i + 1 == parts)], i));
    let line = |parts: u64| Line::new(&(0..40).flat_map(|_| news(parts)).collect::<Vec<_>>());
    assert_eq!([1, 5, 8].map(|parts| line(parts).gather(&Nobody)), [16, 16 * 5, 16 * 8]);
    assert_eq!(line(20).gather(&Nobody), lots::MOST / 20 * 20);
}
