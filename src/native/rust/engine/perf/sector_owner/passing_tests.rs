//! Which record goes by one that waits for its piece, and what becomes of the line then.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Cell;

use super::passing::{World, has_news, in_the_way, names_at};
use super::records::{
    self, BUILT, DEATH, DOORS, HANDED, LEADER, NOTE, Numbers, PIECE, QUICK, Queue, ROOM, Record, TAKEN, TURN,
    ZONE, message_of_two,
};
use super::{budgets, happened, leave, news, pieces, quick, shared_tables, trade, truths};

/// A world with nothing in it.
pub(super) struct Nobody;

impl World for Nobody {
    fn is_here(&self, _: u64) -> bool {
        false
    }

    fn lies_in(&self, _: u64, _: u64) -> bool {
        false
    }
}

/// A sector whose turn waits,
const SECTOR: u64 = 0x100;
/// a ship in it,
const INSIDE: u64 = 0x101;
/// and things of other sectors of the same PC.
const OTHERS: [u64; 6] = [0x201, 0x202, 0x203, 0x204, 0x205, 0x206];
/// The names of two deals.
const DEALS: [u64; 2] = [1 << 63 | 1, 1 << 63 | 2];

/// They.
struct Things;

impl World for Things {
    fn is_here(&self, key: u64) -> bool {
        [SECTOR, INSIDE].contains(&key) || OTHERS.contains(&key)
    }

    fn lies_in(&self, key: u64, home: u64) -> bool {
        key == home || (key, home) == (INSIDE, SECTOR)
    }

    fn things(&self, numbers: &Numbers) -> Option<([u64; quick::KEYS], bool)> {
        let mut things = [0; quick::KEYS];
        things[0] = numbers[pieces::PART];
        Some((things, numbers[pieces::MORE] != 0))
    }
}

/// The record of a piece about this one thing in `SECTOR`; it is everywhere, or on its way still.
fn told_anew(number: u64, thing: u64, is_there: bool) -> Record {
    let mut own = piece(QUICK, number, SECTOR);
    own.numbers[pieces::PART] = thing;
    own.numbers[pieces::MORE] = is_there.into();
    own
}

/// A record whose first numbers are these.
fn record(kind: u8, first: u64, second: u64) -> Record {
    Record { kind, numbers: [first, second, 0, 0, 0, 0, 0, 0] }
}

/// The record of a deal between these two; `at`: where it has its sides.
fn deal(kind: u8, name: u64, at: usize, sides: [u64; 2]) -> Record {
    let mut own = record(kind, name, sides[0]);
    own.numbers[at..at + 2].copy_from_slice(&sides);
    own
}

/// The record of the `number`-th piece, about `key`.
fn piece(kind: u8, number: u64, key: u64) -> Record {
    let mut own = record(kind, number, 1000);
    own.numbers[pieces::KEY] = key;
    own
}

/// A queue with `told`, the first in step 1, each next one a step later.
fn queue(told: &[Record]) -> Box<Queue> {
    let queue = Box::new(Queue::new());
    assert!(told.iter().zip(1..).all(|(&record, tick)| queue.add(record, tick)));
    queue
}

/// A stage of a slot elsewhere waits when what its ship lies in is in the sector whose turn waits, or in a line that stays.
#[test]
fn a_stage_waits_for_what_its_ship_lies_in() {
    let [a, b, c, d, ..] = OTHERS;
    let stage = |slot: u64, holder: u64| {
        let mut own = record(BUILT, slot, 9);
        own.numbers[3] = holder;
        own
    };
    let told = [
        piece(TURN, 1, SECTOR),
        record(DEATH, a, INSIDE),
        stage(b, INSIDE),
        stage(c, a),
        stage(d, 0),
        stage(OTHERS[4], OTHERS[5]),
    ];
    assert_eq!(goes(&queue(&told), 240, 0), told[4..]);
}

/// What goes in a message of so many bytes, while the pieces up to number `held` are everywhere.
fn goes(queue: &Queue, bytes: usize, held: u64) -> Vec<Record> {
    let mut message = vec![0u8; bytes];
    let may_go = |record: &Record| !pieces::has_one(record.kind) || record.numbers[0] <= held;
    let length = queue.message(&mut message, &Things, may_go, |_, _| ());
    records::read(&message[..length]).expect("whole").collect()
}

/// Two scripts end their ships, both of one faction, one of them in the sector whose turn waits: the other one's death goes.
/// Two that one killer shot stay in their order.
#[test]
fn deaths_of_one_faction_do_not_wait_for_each_other() {
    let ends =
        |ship: u64| Record { kind: DEATH, numbers: leave::of_owner([ship, 0, 0xd, 9, 1, 0, 0, 0], DEALS[0]) };
    let told = [piece(TURN, 1, SECTOR), ends(INSIDE), ends(OTHERS[0])];
    assert_eq!(goes(&queue(&told), 240, 0), told[2..]);
    let shot = [told[0], record(DEATH, INSIDE, OTHERS[1]), record(DEATH, OTHERS[0], OTHERS[1])];
    assert!(goes(&queue(&shot), 240, 0).is_empty());
}

/// A ship dies in a zone the others do not know yet: the zone is told in front, and stays there.
#[test]
fn a_death_waits_for_its_zone() {
    let [ship, other, zone, another, ..] = OTHERS;
    let dies = |ship: u64, zone: u64| {
        let mut own = record(DEATH, ship, 0);
        own.numbers[6] = zone;
        own
    };
    let told = [
        piece(TURN, 1, SECTOR),
        record(NOTE, zone, 9), // for whatever reason this one has to wait
        record(ZONE, zone, 0),
        dies(ship, zone),
        dies(other, another),
    ];
    let queue = queue(&told);
    assert_eq!(goes(&queue, 240, 0), told[4..]);
    assert_eq!(goes(&queue, 240, 1), told[..4]);
}

/// What happens in other sectors goes by a turn that waits. What names the sector, something in it, or a deal with
/// something in it waits, and with it all that is about the same things; it keeps its order.
#[test]
fn what_is_about_others_goes_by() {
    let [a, b, c, d, ..] = OTHERS;
    let turn = piece(TURN, 1, SECTOR);
    let stays = [
        record(DEATH, INSIDE, 0),
        record(DEATH, b, INSIDE),
        record(LEADER, c, b),
        deal(trade::START, DEALS[0], 5, [a, INSIDE]),
        record(trade::RENEW, a, 0),
        record(trade::FIELD, SECTOR, 3),
    ];
    let by = [record(BUILT, d, 9), deal(trade::END, DEALS[1], 2, [d, OTHERS[4]]), record(DEATH, d, 0)];
    let told = [turn, stays[0], by[0], stays[1], stays[2], by[1], stays[3], stays[4], by[2], stays[5]];
    let queue = queue(&told);
    assert_eq!(goes(&queue, 240, 0), by);
    assert!(goes(&queue, 240, 0).is_empty());
    // They are done as they went, and the older ones are not done with them.
    assert!(!queue.are_done_to(1) && !queue.are_done_to(9));
    by.iter().for_each(|record| assert!(queue.done(record)));
    assert!(queue.are_done_to(0) && !queue.are_done_to(1) && !queue.has(d) && queue.has(a));
    let rest: Vec<_> = core::iter::once(turn).chain(stays).collect();
    assert_eq!(goes(&queue, 240, 1), rest);
    rest.iter().for_each(|record| assert!(queue.done(record)));
    assert!(queue.are_done_to(99));
    // Every place in the ring is free again.
    assert!((0..ROOM as u64).all(|i| queue.add(record(DEATH, i, 0), 1)));
}

/// A kind nobody knows the numbers of never goes by, nor what has one of them; no piece goes by another.
#[test]
fn what_is_in_doubt_waits() {
    let [a, b, c, d, e, _] = OTHERS;
    let waits = [
        piece(PIECE, 1, a),
        record(NOTE, b, c),
        piece(TURN, 2, SECTOR),
        record(TAKEN, d, 0),
        piece(HANDED, 3, e),
        record(DEATH, c, 0),
        record(DEATH, e, 0),
        record(DEATH, a, 0),
        record(trade::END, 77, d),
    ];
    let queue = queue(&waits);
    assert!(goes(&queue, 240, 0).is_empty());
    assert_eq!(goes(&queue, 240, 3), waits);
}

/// News for the script `script`: `letters` words without a meaning, then the key `about`.
fn news(script: u64, about: u64, letters: u32) -> Vec<Record> {
    let mut words = vec![0, 2, script as u32, 0, 0xaaaa, 0xbbbb, 0xcccc, 0xdddd, 7];
    words.extend((0..letters).map(|i| 0x7000_0000 + i));
    words.extend([about as u32, (about >> 32) as u32, 5]);
    words[0] = words.len() as u32;
    let words: Vec<_> = words.into_iter().map(Cell::new).collect();
    news::parts(&words).map(|(kind, numbers)| Record { kind, numbers }).collect()
}

/// News for a script of another sector goes by, all its parts in a row, also where a message ends between two of them;
/// what speaks of something in the sector stays, wherever its key stands, and news for one script keeps its order.
#[test]
fn news_goes_by_as_one() {
    let [a, b, ..] = OTHERS;
    let turn = vec![piece(TURN, 1, SECTOR)];
    let inside = [news(31, INSIDE, 4), news(32, INSIDE, 5)];
    let (same, by) = (news(31, a, 0), news(33, b, 12));
    let short = vec![record(DEATH, a, 0)];
    assert!(by.len() == 2 && inside[0].len() == 1 && same.len() == 1);
    let told = [&turn, &inside[0], &same, &inside[1], &by, &short].map(Vec::as_slice).concat();
    let queue = queue(&told);
    // `a` is in news that stays, so its death does, too.
    let first = goes(&queue, 70, 0);
    assert_eq!(first, by[..1]);
    assert_eq!(goes(&queue, 240, 1), [&by[1..], &turn, &inside[0], &same, &inside[1], &short].concat());
}

/// The line is stuck while the same record waits, whatever goes by it.
#[test]
fn what_goes_by_does_not_hide_a_line_that_is_stuck() {
    let [a, b, c, ..] = OTHERS;
    let queue = queue(&[piece(TURN, 1, SECTOR), record(DEATH, a, 0)]);
    assert!(goes(&queue, 60, 0).len() == 1 && !queue.is_stuck());
    assert!(queue.add(record(DEATH, b, 0), 3));
    assert!(goes(&queue, 60, 0).len() == 1 && queue.is_stuck());
    assert!(queue.add(piece(TURN, 2, SECTOR), 4) && queue.add(record(DEATH, c, 0), 4));
    assert!(goes(&queue, 60, 1).len() == 2 && !queue.is_stuck());
    assert!(goes(&queue, 60, 1).is_empty() && queue.is_stuck());
    assert!(goes(&queue, 60, 2).len() == 1 && !queue.is_stuck());
}

/// The same while messages are full of one long piece of news, and never come to the record that waits.
#[test]
fn long_news_does_not_hide_a_line_that_is_stuck() {
    let long = news(33, OTHERS[0], 180);
    assert_eq!(long.len(), 12);
    let queue = queue(&[piece(TURN, 1, SECTOR)]);
    assert!(goes(&queue, 90, 0).is_empty() && !queue.is_stuck());
    assert!(goes(&queue, 90, 0).is_empty() && queue.is_stuck());
    assert!(long.iter().all(|&part| queue.add(part, 2)));
    let mut heard = Vec::new();
    while heard.len() < long.len() {
        let some = goes(&queue, 90, 0);
        assert!(!some.is_empty() && queue.is_stuck());
        heard.extend(some);
    }
    assert_eq!(heard, long);
    // Now it goes, at the head of a message that is full.
    assert!(long.iter().all(|&part| queue.add(part, 3)));
    let last = goes(&queue, 90, 1);
    assert!(last.len() == 2 && last[0].kind == TURN && !queue.is_stuck());
}

/// A thing told by itself goes by the turn of its own sector once its piece is there; what is told of it behind that comes
/// behind it, though the turn holds that up.
#[test]
fn a_thing_told_anew_goes_by_the_turn() {
    let turn = piece(TURN, 1, SECTOR);
    let anew = told_anew(2, INSIDE, true);
    let own = queue(&[turn, anew, record(DEATH, INSIDE, 0)]);
    assert_eq!(goes(&own, 200, 0), [anew]);
    assert_eq!(goes(&own, 200, 1), [turn, record(DEATH, INSIDE, 0)]);
    let waits = queue(&[turn, told_anew(2, INSIDE, false), record(DEATH, OTHERS[0], 0)]);
    assert_eq!(goes(&waits, 200, 0), [record(DEATH, OTHERS[0], 0)]);
}

/// It goes by nothing else that is about it, nor by a piece that has it, and nothing about it goes by it while it waits.
#[test]
fn a_thing_told_anew_keeps_its_place_among_its_own() {
    let turn = piece(TURN, 1, SECTOR);
    let anew = told_anew(2, INSIDE, true);
    for before in [record(DEATH, INSIDE, 0), piece(PIECE, 3, INSIDE), piece(HANDED, 3, SECTOR)] {
        let own = queue(&[turn, before, anew]);
        assert!(goes(&own, 200, 0).is_empty(), "{before:?}");
    }
    // The older piece about a part of it would come behind the newer one about the whole, and set the part back.
    assert!(goes(&queue(&[told_anew(2, INSIDE, false), told_anew(3, SECTOR, true)]), 200, 0).is_empty());
    let [a, b, ..] = OTHERS;
    let own = queue(&[told_anew(2, a, false), record(DEATH, a, 0), record(DEATH, b, 0)]);
    assert_eq!(goes(&own, 200, 0), [record(DEATH, b, 0)]);
}

/// Whoever may go by has a door and no piece, and names something.
#[test]
fn who_goes_by_is_known() {
    for (kind, names) in (0..=u8::MAX).filter_map(|kind| Some((kind, names_at(kind)?))) {
        assert!(DOORS.iter().any(|door| (door.first..=door.last).contains(&kind)), "{kind}");
        assert!(names != 0 && !pieces::has_one(kind) && !records::NEWS.contains(&kind), "{kind}");
    }
}

/// The words of news that says `code` of `object`, an event with no list of scripts.
fn words(code: u32, object: u64) -> [u32; 7] {
    [7, code, 77, 0, object as u32, (object >> 32) as u32, 0]
}

/// The records of such news.
fn news_of(words: &[u32]) -> Vec<Record> {
    let words: Vec<Cell<u32>> = words.iter().map(|&word| Cell::new(word)).collect();
    news::parts(&words).map(|(kind, numbers)| Record { kind, numbers }).collect()
}

/// Whether what happened to `object` goes in front of `waits`, for the script `script`.
fn goes_first(object: u64, script: u64, waits: &[Record]) -> bool {
    let words = words(happened::CODE, object);
    let word = |at: usize| words.get(at).copied();
    in_the_way(words.len(), word, core::iter::once(script), waits.iter().copied(), &Things).is_none()
}

/// What happened goes in front of all that is about others, a turn as well as a deal, and stays behind what is about the
/// same thing, about what that is in, or for the same script.
#[test]
fn what_happened_goes_in_front_of_what_is_about_others() {
    const SCRIPT: u64 = 0x9_0000_0009;
    let [a, b, c, ..] = OTHERS;
    let turn = piece(TURN, 1, SECTOR);
    let others = [turn, record(DEATH, b, c), deal(trade::START, DEALS[0], 5, [b, c]), record(NOTE, c, 7)];
    assert!(goes_first(a, SCRIPT, &[]) && goes_first(a, SCRIPT, &others));
    assert!(!goes_first(INSIDE, SCRIPT, &others), "the turn is about where it is");
    assert!(
        !goes_first(a, SCRIPT, &[record(records::DOING, b, c)]),
        "what a script did goes before what it says"
    );
    for about in [record(DEATH, a, 0), record(NOTE, 5, a), deal(trade::START, DEALS[0], 5, [b, a])] {
        assert!(!goes_first(a, SCRIPT, &[turn, about]), "{about:?}");
    }
    assert!(
        !goes_first(a, SCRIPT, &[told_anew(1, a, true)]) && goes_first(a, SCRIPT, &[told_anew(1, b, true)])
    );
}

/// The same of news that waits. A name in it may begin at any word, also at the last one of a part.
#[test]
fn what_happened_keeps_its_order_with_other_news() {
    const SCRIPT: u64 = 0x9_0000_0009;
    let [a, b, ..] = OTHERS;
    assert!(goes_first(a, SCRIPT, &news_of(&words(happened::CODE, b))));
    assert!(!goes_first(a, SCRIPT, &news_of(&words(happened::CODE, a))));
    assert!(!goes_first(a, SCRIPT, &news_of(&words(shared_tables::CODE, b))), "a table goes first");
    assert!(!goes_first(a, SCRIPT, &news_of(&[4, 3, 0, 0])), "and so does a line for the players");
    for at in 2..30 {
        let mut long = [0; 32];
        long[1] = happened::CODE;
        (long[at], long[at + 1]) = (SCRIPT as u32, (SCRIPT >> 32) as u32);
        assert!(!goes_first(a, SCRIPT, &news_of(&long)), "at {at}");
        assert!(goes_first(a, SCRIPT + 1, &news_of(&long)), "at {at}");
    }
}

/// The world of a PC whose third list has the script 9.
struct Listed;

impl World for Listed {
    fn is_here(&self, key: u64) -> bool {
        Things.is_here(key)
    }

    fn lies_in(&self, key: u64, home: u64) -> bool {
        Things.lies_in(key, home)
    }

    fn lists_with(&self, is: impl Fn(u64) -> bool) -> u64 {
        u64::from(is(9)) << 2
    }
}

/// An event for a list that waits names none of its scripts: who is in it stays behind it, others do not, and one for a
/// list stays behind every event.
#[test]
fn an_event_keeps_its_order_with_those_for_lists() {
    let [a, b, ..] = OTHERS;
    let with = |lists, object| {
        let mut own = words(happened::CODE, object);
        own[happened::LISTS] = lists;
        own
    };
    let first = |lists, script: u64, waits: &[u32]| {
        let own = with(lists, a);
        let word = |at: usize| own.get(at).copied();
        in_the_way(own.len(), word, core::iter::once(script), news_of(waits).into_iter(), &Listed).is_none()
    };
    for (lists, script, waits, goes) in [
        (0, 9, with(3, b), false),
        (0, 9, with(0x0305, b), false),
        (0, 9, with(0x0405, b), true),
        (0, 8, with(3, b), true),
        (0, 9, with(0, b), true),
        (5, 8, with(3, b), false),
        (5, 8, with(0, b), false),
        (5, 8, words(budgets::CODE, b), true),
    ] {
        assert_eq!(first(lists, script, &waits), goes, "{lists:x} {script} {waits:x?}");
    }
}

/// News is known by the word it begins with, and by no other.
#[test]
fn news_is_known_by_its_first_part() {
    let mut long = [truths::CODE; 40];
    long[1] = happened::CODE;
    let waits =
        [vec![record(DEATH, 1, u64::MAX)], news_of(&long), news_of(&words(budgets::CODE, 1))].concat();
    let has = |code| has_news(waits.iter().copied(), code);
    assert_eq!([happened::CODE, budgets::CODE, truths::CODE].map(has), [true, true, false]);
}

/// More names than there is room for: nobody can say, and it keeps its place.
#[test]
fn with_too_many_names_nothing_goes_first() {
    let own = words(happened::CODE, OTHERS[0]);
    let goes =
        |many: u64| in_the_way(own.len(), |at| own.get(at).copied(), 1..=many, core::iter::empty(), &Things);
    assert_eq!([goes(40), goes(100)], [None, Some(0)]);
    let waits = [record(DEATH, OTHERS[1], 0), record(DEATH, OTHERS[0], 0)];
    let by = |waits: &[Record]| {
        in_the_way(own.len(), |at| own.get(at).copied(), 1..=1, waits.iter().copied(), &Things)
    };
    assert_eq!([by(&waits[..1]), by(&waits)], [None, Some(DEATH)]);
}

/// The records of a message of both lines, the first of which may have `share` bytes; the step each was told in is in `told`.
fn of_two(lines: [&Queue; 2], bytes: usize, share: usize, told: &mut Vec<u64>) -> Vec<Record> {
    let mut message = vec![0u8; bytes];
    let note = |_: &Record, tick| told.push(tick);
    let length = message_of_two(lines, &mut message, share, &Things, |_| true, note);
    let own: Vec<_> = records::read(&message[..length]).expect("whole").collect();
    for record in &own {
        assert!(lines[0].done(record) || lines[1].done(record));
    }
    own
}

/// Two lines go in one message, the first one's in front; what was told since something of that waits stays for later.
#[test]
fn the_first_line_goes_in_front_and_nothing_goes_by_it() {
    let first = queue(&[]);
    let others = queue(&[]);
    for tick in 1..=8 {
        assert!(others.add(record(DEATH, tick, 0), tick));
    }
    let own: Vec<_> = (0..4).map(|i| record(records::FIRST_NEWS[1], u64::MAX - i, u64::MAX)).collect();
    own.iter().for_each(|&own| assert!(first.add(own, 6)));
    let mut told = Vec::new();
    // Room for two of the first, and for all that was told before them.
    let heard = of_two([&first, &others], 240, 50, &mut told);
    assert_eq!(heard[..2], own[..2]);
    assert_eq!(heard[2..], (1..6).map(|ship| record(DEATH, ship, 0)).collect::<Vec<_>>());
    assert_eq!(told, [6, 6, 1, 2, 3, 4, 5]);
    let heard = of_two([&first, &others], 240, 240, &mut told);
    assert_eq!(heard[..2], own[2..]);
    assert_eq!(heard[2..], (6..9).map(|ship| record(DEATH, ship, 0)).collect::<Vec<_>>());
    assert!(of_two([&first, &others], 240, 120, &mut told).is_empty());
    assert!(first.are_done_to(u64::MAX) && others.are_done_to(u64::MAX));
    assert!(others.add(own[0], 9));
    assert_eq!(of_two([&first, &others], 240, 0, &mut told), [own[0]], "none of the first");
    assert_eq!(of_two([&first, &others], 0, 0, &mut told), []);
}

/// Neither line keeps the other from its room for long.
#[test]
fn both_lines_have_room() {
    let has = |room, is_shared| [0, 1].map(|tick| records::first_has(room, is_shared, tick));
    assert_eq!([has(240, false), has(30, false), has(0, true)], [[240; 2], [30; 2], [0; 2]]);
    assert_eq!([has(240, true), has(100, true)], [[120; 2], [100, 0]]);
    let longest = record(records::NEWS[0], u64::MAX, u64::MAX);
    let lines = [queue(&[Record { numbers: [u64::MAX; records::NUMBERS], ..longest }]), queue(&[])];
    let [first, others] = &lines;
    assert_eq!(of_two([first, others], 240, has(240, true)[0], &mut Vec::new()).len(), 1);
}
