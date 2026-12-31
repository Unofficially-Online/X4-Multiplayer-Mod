//! Tests of how much hull and shield a thing has left for everybody.
extern crate std;

use std::vec::Vec;

use super::hurt::{ASKED, Left, TOLD_BYTES, counts_with, covers, fits, pack, share_of, split, unpack};
use super::struck::Kept;

/// A ship with so much hull and shield, of 400 each.
fn ship(hull: f64, shield: f64) -> Left {
    Left { much: [hull, shield], share: [hull, shield].map(|left| (left / 4.0) as f32) }
}

/// Everybody knows of a thing what was told last, and of a whole one nothing: that is another answer than "it has none left".
#[test]
fn a_thing_has_what_was_told() {
    let all = Kept::<Left, 64>::new();
    assert_eq!(all.told(7, 100), None);
    assert!(all.tell((7, 100, ship(120.0, 0.0)), |_| false));
    assert_eq!((all.told(7, 100), all.told(7, 200), all.told(8, 100)), (Some(ship(120.0, 0.0)), None, None));
    assert!(all.tell((7, 100, ship(0.0, 0.0)), |_| false));
    assert_eq!(all.told(7, 100), Some(ship(0.0, 0.0)));
    all.left(7);
    assert_eq!(all.told(7, 100), None);
}

/// Of a whole thing the answers are those X4 gives itself: all there is, and a share of 100, or none where there is nothing.
#[test]
fn a_whole_thing_has_all_there_is() {
    assert_eq!(Left::all([400.0, 400.0]), ship(400.0, 400.0));
    assert_eq!(Left::all([5200.0, 0.0]), Left { much: [5200.0, 0.0], share: [100.0, 0.0] });
}

/// A part counts for what its ship is worth with the hull that was told, whatever is left of it here; one nothing was told of
/// counts with all of it, also where it was shot off a moment ago, and what nothing can hurt with none, as X4 has it.
#[test]
fn a_part_is_worth_what_was_told() {
    let here = [100.0, 31.5, 0.0];
    let unasked = || -> Option<Left> { unreachable!("it was told") };
    assert_eq!(here.map(|own| counts_with(own, Some(ship(120.0, 400.0)), unasked)), [30.0; 3]);
    assert_eq!(here.map(|own| counts_with(own, None, || Some(Left::all([400.0, 0.0])))), [100.0; 3]);
    let can_not_be_hurt = || Some(Left::all([0.0, 0.0]));
    assert_eq!((counts_with(0.0, None, can_not_be_hurt), counts_with(0.0, None, || None)), (0.0, 0.0));
}

/// The answers as X4 lays out a value: its type, then a long fraction or a short one.
#[test]
fn the_answers_are_values_of_x4() {
    let own = Left { much: [1234.5, 60.25], share: [12.5, 0.75] };
    assert_eq!(own.answer(0), [7, 1234.5f64.to_bits()]);
    assert_eq!(own.answer(1), [4, 12.5f32.to_bits().into()]);
    assert_eq!(own.answer(2), [7, 60.25f64.to_bits()]);
    assert_eq!(own.answer(3), [4, 0.75f32.to_bits().into()]);
}

/// A record says it bit by bit, and what is cut short is no record.
#[test]
fn a_record_says_what_is_left() {
    let things = [(0x3e_ea20, ship(120.5, 0.1)), (u64::MAX, Left { much: [1e-9, 0.0], share: [0.3, 0.0] })];
    let mut room = [0xaau8; 80];
    let bytes = pack(&mut room, things.into_iter()).expect("room");
    assert_eq!((bytes, TOLD_BYTES), (4 + 2 * 32, 32));
    let (told, rest) = split(&room).expect("two things");
    assert_eq!((told.len(), rest.len()), (bytes - 4, room.len() - bytes));
    assert_eq!(unpack(told).collect::<Vec<_>>(), things);
    assert!(split(&room[..bytes - 1]).is_none() && split(&room[..3]).is_none());
    assert_eq!(pack(&mut room[..40], things.into_iter()), None);
}

/// A search wants things above a share, below it, or with just that one; what is as good as the same fits each of them, as in X4.
#[test]
fn a_search_finds_what_x4_would_find() {
    let answers = |share: f32| [1, -1, 0].map(|side| fits(share, 50.0, side));
    assert_eq!(answers(80.0), [true, false, false]);
    assert_eq!(answers(20.0), [false, true, false]);
    assert_eq!(answers(50.0), [true, true, true]);
    assert_eq!(answers(50.00001), [true, true, true]);
    assert!(fits(100.0, 100.0, -1) && !fits(0.0, 100.0, 1));
}

/// Only what is left is told, not how much there is at most.
#[test]
fn four_questions_are_covered() {
    assert!(ASKED.into_iter().all(covers));
    assert!(![0x371, 0x37b, 0x1f5, 0].into_iter().any(covers));
}

/// What comes back of a ship goes by the hull of all its parts together, as X4 works it out; a part without a hull is none.
#[test]
fn a_ship_gives_back_by_all_its_hull() {
    assert_eq!(share_of([[400.0, 400.0], [100.0, 100.0]].into_iter()), 1.0);
    assert_eq!(share_of([[100.0, 400.0], [0.0, 100.0]].into_iter()), 0.2);
    assert_eq!(share_of([[100.0, 400.0], [50.0, 0.0]].into_iter()), 0.25);
    assert_eq!((share_of([[5.0, 0.0]].into_iter()), share_of([].into_iter())), (0.0, 0.0));
    // In any order.
    let parts: Vec<_> = (1..40).map(|own| [f64::from(own) / 7.0, 1e3 / f64::from(own)]).collect();
    let shares = [share_of(parts.iter().copied()), share_of(parts.iter().rev().copied())];
    assert_eq!(shares[0].to_bits(), shares[1].to_bits());
    assert!(shares[0] > 0.0 && shares[0] < 1.0);
}
