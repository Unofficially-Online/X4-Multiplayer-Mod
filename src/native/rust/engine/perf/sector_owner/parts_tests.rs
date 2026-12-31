//! Which part of a turn may follow which, and how much of turns a message takes.
extern crate std;
use std::vec::Vec;

use super::parts::{Chain, FOLLOWED, Load, may_go};
use super::passing_tests::Nobody;
use super::pieces::{BYTES_AT, KEY, MORE, PART};
use super::records::{NUMBERS, Queue, Record, TURN};

/// The parts of a turn come one after the other; a turn in one piece, or a new one, can begin at any time.
#[test]
fn a_part_follows_the_one_before_it() {
    let chain = Chain::new();
    let parts = |chain: &Chain, parts: &[(u32, u64, u64, bool)]| {
        parts.iter().map(|&(slot, key, part, more)| chain.takes(slot, key, part, more)).collect::<Vec<_>>()
    };
    // Two slots at one time, a turn in one piece between them, and the next turn of the same sector.
    let good = [(1, 7, 1, true), (2, 9, 1, true), (1, 7, 2, true), (3, 5, 0, false), (2, 9, 2, false)];
    assert_eq!(parts(&chain, &good), [true; 5]);
    assert_eq!(parts(&chain, &[(1, 7, 3, false), (1, 7, 1, true), (1, 7, 2, false)]), [true; 3]);
    // The last one is over; one is left out; one is of another sector; a slot nobody has.
    assert_eq!(parts(&chain, &[(1, 7, 3, false)]), [false]);
    assert_eq!(parts(&chain, &[(1, 7, 1, true), (1, 7, 3, true)]), [true, false]);
    assert_eq!(parts(&chain, &[(2, 7, 1, true), (2, 8, 2, false)]), [true, false]);
    assert_eq!(parts(&chain, &[(99, 7, 1, true)]), [false]);
    // Who left in the middle of a turn: the next one there begins anew.
    assert_eq!(parts(&chain, &[(4, 7, 1, true), (4, 6, 1, true), (4, 6, 2, false)]), [true; 3]);
}

/// A message takes as much of turns as one part may have, the first piece always, and everything else beside it; the order
/// stays. A turn in parts begins when none of the one before it waits.
#[test]
fn a_message_takes_as_much_as_one_part() {
    let turn = |bytes, part, more| {
        let mut numbers = [1; NUMBERS];
        (numbers[KEY], numbers[BYTES_AT], numbers[MORE], numbers[PART]) = (7, bytes, more, part);
        Record { kind: TURN, numbers }
    };
    let other = Record { kind: super::records::DEATH, numbers: [3; NUMBERS] };
    let all = [
        other,
        turn(130, 1, FOLLOWED),
        other,
        turn(130, 2, FOLLOWED),
        turn(20, 3, 0),
        turn(50, 0, 0),
        turn(60, 0, 0),
        turn(10, 0, 0),
    ];
    for (most, messages) in [(128, [3, 1, 2, 2, 0]), (0, [8, 0, 0, 0, 0])] {
        let queue = Queue::new();
        assert!(all.iter().all(|&record| queue.add(record, 1)));
        let mut waits = Vec::new();
        let sent = messages.map(|_| {
            waits.push(queue.parts());
            let mut count = 0;
            let load = Load::new(most);
            queue.message(
                &mut [0; 240],
                &Nobody,
                |record| load.takes(record.kind, &record.numbers),
                |_, _| count += 1,
            );
            count
        });
        assert_eq!(sent, messages);
        assert_eq!(waits, if most == 0 { [3, 0, 0, 0, 0] } else { [3, 2, 1, 0, 0] });
    }
}

/// A turn begins when nothing of the one before it waits, and its first parts go at once. Those behind them wait while so many
/// stand before what else this PC tells, or have no room on the lane.
#[test]
fn a_large_turn_does_not_go_at_once() {
    let goes = |gone, waiting, has_way, has_room| may_go(gone, waiting, has_way, has_room);
    assert_eq!(
        [goes(0, 0, true, false), goes(0, 1, true, true), goes(0, 0, false, true)],
        [true, false, false]
    );
    assert!((1..22).all(|gone| goes(gone, gone, false, false)));
    assert_eq!(
        [goes(22, 21, false, true), goes(22, 22, true, true), goes(22, 21, true, false)],
        [true, false, false]
    );
    // One that has 60 parts, of which a message takes one: never more than 22 of them wait, and none is left out.
    let (mut gone, mut waiting, mut steps) = (0, 0_u64, 0);
    while gone < 60 {
        while gone < 60 && goes(gone, waiting, true, true) {
            (gone, waiting) = (gone + 1, waiting + 1);
        }
        assert!(waiting <= 22);
        (waiting, steps) = (waiting - 1, steps + 1);
    }
    assert_eq!(steps, 39);
}
