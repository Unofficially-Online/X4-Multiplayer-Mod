//! A click that waits: when it may go, and what it names.
extern crate std;

use std::vec::Vec;

use super::clicks_wait::{Kept, ask, asked, kept_by, may_go, names, pieces_of, references};
use super::pieces;
use super::records::{AGAIN, CLICK, NUMBERS, Queue, Record};

/// It goes once its record is here and so many calls of `quick` have come as the record says; none may be needed.
#[test]
fn a_click_goes_when_all_it_names_is_told() {
    assert!(!may_go(100, None, 0, 101));
    assert!(!may_go(100, None, 3, 101), "what is told before the record does not do");
    assert!(may_go(100, Some(0), 0, 101));
    assert!(!may_go(100, Some(2), 1, 130));
    assert!(may_go(100, Some(2), 2, 130));
}

/// One piece for each sector of its own PC, as that says, and one for each thing in another's place.
#[test]
fn a_click_waits_for_what_its_record_says() {
    assert_eq!(pieces_of(&[1601, 0, 0, 0, 0, 0, 0, 0]), 0);
    assert_eq!(pieces_of(&[1601, 2, 0, 0, 0, 0, 0, 0]), 2);
    assert_eq!(pieces_of(&[1601, 2, 77, 0, 78, 0, 0, 0]), 4);
}

/// Each thing in another's place is asked of the PC it was with, whatever number of pieces stands beside that. So exactly one
/// PC answers, also when the thing is gone there.
#[test]
fn a_thing_is_asked_of_one_pc() {
    let mut numbers = [1601, 0, 0, 0, 0, 0, 0, 0];
    for (at, (key, slot)) in [(77, 2), (78, 8), (79, 1), (80, 3), (81, 8), (82, 5)].into_iter().enumerate() {
        ask(&mut numbers, at, key, slot);
    }
    numbers[1] |= 16;
    let all: Vec<_> = asked(&numbers).collect();
    assert_eq!(all, [(77, 2), (78, 8), (79, 1), (80, 3), (81, 8), (82, 5)]);
    assert_eq!(pieces_of(&numbers), 16 + 6);
}

/// Who left tells nothing any more: after 180 steps the click goes all the same, and not a step earlier.
#[test]
fn a_click_waits_no_longer_than_that() {
    assert!(!may_go(100, None, 0, 280) && may_go(100, None, 0, 281));
    assert!(!may_go(100, Some(1), 0, 280) && may_go(100, Some(1), 0, 281));
}

/// A name may stand at any byte; bytes too short for one hold none.
#[test]
fn a_reference_may_stand_anywhere() {
    let bytes: Vec<u8> = (0..14).collect();
    let all: Vec<_> = references(&bytes).map(|own| (own[0], own[11])).collect();
    assert_eq!(all, [(0, 11), (1, 12), (2, 13)]);
    assert_eq!(references(&bytes[..11]).count(), 0);
}

/// Each thing once, in the order it is named, no nameless one; what has no room is counted.
#[test]
fn a_thing_is_told_once() {
    let mut room = [0; 16];
    assert_eq!(names(&mut room, [7, 0, 9, 7, 8, 9].into_iter()), 0);
    assert_eq!(room[..4], [7, 9, 8, 0]);
    assert_eq!(names(&mut room, 7..30), 7, "7, 9 and 8 are there, 13 more have room, 7 of 20 have none");
    assert!(room.iter().all(|&own| own != 0));
}

/// The record that puts a ship anew holds back that ship's player's clicks while it is on its way: it counts for no other
/// question, and one that is about another ship or of another kind does not hold them.
#[test]
fn a_ship_put_anew_is_seen_on_its_way() {
    let line = std::boxed::Box::new(Queue::new());
    let mut numbers = [0; NUMBERS];
    numbers[pieces::KEY] = 0x77;
    assert!(line.add(Record { kind: AGAIN, numbers }, 1));
    assert!(line.has_of(AGAIN, pieces::KEY, 0x77) && !line.has(0x77));
    assert!(!line.has_of(AGAIN, pieces::KEY, 0x78) && !line.has_of(CLICK, pieces::KEY, 0x77));
}

/// THE FAULT, by what test-meets-0510 did from step 1,327 on: a new click every fifth step, each under way for `long`, and the ship
/// its player is in, which goes when none is, from step 20 on. When it goes, None: never in a sector's patience; and how many
/// clicks were never told by then.
fn goes_in(long: u64, kept: impl Fn(bool, u64) -> Option<Kept>) -> (Option<u64>, u64) {
    let (mut ends, mut waits, mut run) = (Vec::new(), 0, 0);
    let goes = (1..=1_200_u64).find(|&step| {
        waits += u64::from(step.is_multiple_of(5));
        ends.retain(|&end| end > step);
        let is_next = step > 20;
        if is_next && ends.is_empty() {
            return true;
        }
        run = if kept(is_next, run).is_some() {
            run + 1
        } else {
            ends.extend((0..waits).map(|_| step + long));
            waits = 0;
            0
        };
        false
    });
    (goes, waits)
}

/// Its turn comes: the clicks told end, and no further one is told. Those wait, and none is lost.
#[test]
fn a_player_who_clicks_all_the_time_does_not_keep_the_ship() {
    assert_eq!(goes_in(15, |_, _| kept_by(false, false, 0)).0, None, "as it was");
    assert_eq!(goes_in(15, |is_next, run| kept_by(false, is_next, run)), (Some(35), 3));
}

/// Clicks that take too long do not keep the others for ever: they are told after 60 steps, and then the ship has its turn again.
#[test]
fn a_click_is_late_by_so_much_and_no_more() {
    assert_eq!((kept_by(false, true, 59), kept_by(false, true, 60)), (Some(Kept::ShipIsNext), None));
    assert_eq!([false, true].map(|next| kept_by(true, next, 60)), [Some(Kept::ShipGoes); 2]);
    assert_eq!(goes_in(70, |is_next, run| kept_by(false, is_next, run)).0, None);
    assert!(goes_in(59, |is_next, run| kept_by(false, is_next, run)).0.is_some());
}
