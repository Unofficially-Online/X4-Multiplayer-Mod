//! What a wish for a wreck says, and what a ship is told that asks again.
extern crate std;
use std::vec::Vec;

use super::salvage::{Answer, HELD, Holds, KEPT, PATIENCE, REPOSE, SOON, Wishes, packed, unpacked};

/// A place comes back on its two metres, with its marks.
#[test]
fn a_place_goes_and_comes_back() {
    for (place, marks) in [
        ([0.0, 0.0, 0.0], [0, 0, 0]),
        ([123_456.0, -78_900.0, 2.0], [0, 1, 0]),
        ([-1_000_000.0, 1_000_000.0, -2.0], [1, 0, 1]),
    ] {
        assert_eq!(packed(place, marks).map(unpacked), Some((place, marks)));
    }
    let (near, _) = packed([101.9, -101.9, 0.7], [1, 1, 1]).map(unpacked).unwrap();
    assert!(near.iter().zip([101.9_f32, -101.9, 0.7]).all(|(own, told)| (own - told).abs() < 2.0));
}

/// What is no place in a sector is not told.
#[test]
fn a_place_too_far_out_has_no_number() {
    for metres in [2_000_000.0, -2_000_000.0, f32::NAN, f32::INFINITY] {
        assert_eq!(packed([0.0, metres, 0.0], [0, 0, 0]), None);
    }
}

/// A wish is told once; who asks again waits, then gets the wreck, once.
#[test]
fn a_wish_is_told_once() {
    let all = Wishes::<2>::new();
    assert_eq!(all.asks(7, [1, 2, 3], 10), Answer::Tell);
    assert_eq!(all.asks(7, [1, 2, 3], 25), Answer::Wait);
    all.came(7, [1, 2, 4], 99, 28);
    all.came(8, [1, 2, 3], 99, 28);
    assert_eq!(all.asks(7, [1, 2, 3], 30), Answer::Wait);
    all.came(7, [1, 2, 3], 99, 31);
    assert_eq!(all.asks(7, [1, 2, 3], 40), Answer::Wreck(99));
    assert_eq!(all.asks(7, [1, 2, 3], 41), Answer::Tell);
}

/// There is nothing at one place: the script hears it, and may ask for another at once.
#[test]
fn nothing_there_is_an_answer() {
    let all = Wishes::<1>::new();
    assert_eq!(all.asks(7, [1, 2, 3], 10), Answer::Tell);
    all.came(7, [1, 2, 3], 0, 20);
    assert_eq!(all.asks(7, [1, 2, 3], 30), Answer::Nothing);
    assert_eq!(all.asks(7, [5, 2, 3], 90), Answer::Tell);
    all.came(7, [5, 2, 3], 99, 95);
    assert_eq!(all.asks(7, [5, 2, 3], 105), Answer::Wreck(99));
}

/// A script whose place is another each time gets the wreck of its first look.
#[test]
fn a_place_that_changes_is_the_same_wish() {
    let all = Wishes::<1>::new();
    assert_eq!(all.asks(7, [1, 2, 3], 10), Answer::Tell);
    assert_eq!(all.asks(7, [1, 5, 3], 25), Answer::Wait);
    all.came(7, [1, 2, 3], 99, 26);
    assert_eq!(all.asks(7, [1, 6, 3], 40), Answer::Wreck(99));
}

/// One that asks for another sector or ware each time does not sleep for ever, whether its record has come or not.
#[test]
fn another_wish_each_time_is_not_waited_for() {
    let all = Wishes::<1>::new();
    assert_eq!(all.asks(7, [1, 2, 3], 10), Answer::Tell);
    assert_eq!(all.asks(7, [5, 2, 3], 25), Answer::Alone);
    all.came(7, [1, 2, 3], 99, 26);
    assert_eq!(all.asks(7, [1, 2, 6], 40), Answer::Tell);
    all.came(7, [1, 2, 6], 99, 45);
    assert_eq!(all.asks(7, [1, 2, 7], 55), Answer::Alone);
    // Long after, it is a new wish.
    assert_eq!(all.asks(7, [1, 2, 3], 60), Answer::Tell);
    all.came(7, [1, 2, 3], 99, 70);
    assert_eq!(all.asks(7, [8, 2, 3], 71 + SOON), Answer::Tell);
}

/// Nobody waits for ever, and nobody gets what was made long ago.
#[test]
fn a_wish_grows_old() {
    let all = Wishes::<1>::new();
    assert_eq!(all.asks(7, [1, 2, 3], 10), Answer::Tell);
    assert_eq!(all.asks(8, [1, 2, 3], 10 + PATIENCE), Answer::Alone);
    assert_eq!(all.asks(7, [1, 2, 3], 11 + PATIENCE), Answer::Alone);
    assert_eq!(all.asks(7, [1, 2, 3], 700), Answer::Tell);
    all.came(7, [1, 2, 3], 99, 710);
    assert_eq!(all.asks(7, [1, 2, 3], 711 + SOON), Answer::Tell);
    // Its place is another's once it is old.
    assert_eq!(all.asks(8, [1, 2, 3], 712 + SOON + PATIENCE), Answer::Tell);
}

/// Who does not sleep hears that there are none until it looks again, and then has the wreck every PC made meanwhile.
#[test]
fn who_does_not_sleep_finds_it_at_the_next_look() {
    let all = Wishes::<1>::new();
    let looks = |ship, what, tick| all.looks(ship, what, tick, |wreck| wreck == 99);
    assert_eq!(looks(7, [1, 2, 3], 10), Answer::Tell);
    // In the same round of its script it asks for other sectors: one wish at a time.
    assert_eq!(looks(7, [5, 2, 3], 70), Answer::Wait);
    all.came(7, [1, 2, 3], 99, 16);
    assert_eq!(looks(7, [1, 6, 3], 1_400), Answer::Wreck(99));
    assert_eq!(looks(7, [1, 6, 3], 2_000), Answer::Tell);
    // The wreck is gone: another one is wished for.
    all.came(7, [1, 6, 3], 98, 2_006);
    assert_eq!(looks(7, [1, 6, 3], 2_900), Answer::Tell);
}

/// Where nothing can be made it does not ask at every look; for another sector it may.
#[test]
fn who_does_not_sleep_does_not_ask_at_every_look() {
    let all = Wishes::<1>::new();
    let looks = |ship, what, tick| all.looks(ship, what, tick, |_| true);
    assert_eq!(looks(7, [1, 2, 3], 10), Answer::Tell);
    all.came(7, [1, 2, 3], 0, 16);
    assert_eq!(looks(7, [1, 2, 3], 16 + REPOSE), Answer::Nothing);
    assert_eq!(looks(7, [1, 2, 3], 17 + REPOSE), Answer::Tell);
    all.came(7, [1, 2, 3], 0, 1_300);
    assert_eq!(looks(7, [5, 2, 3], 1_301), Answer::Tell);
    // A record that never came, and a wreck nobody fetched, make room for another ship.
    assert_eq!(looks(8, [1, 2, 3], 1_301 + PATIENCE), Answer::Alone);
    assert_eq!(looks(8, [1, 2, 3], 1_302 + PATIENCE), Answer::Tell);
    all.came(8, [1, 2, 3], 99, 2_000);
    assert_eq!(looks(9, [1, 2, 3], 2_000 + KEPT), Answer::Alone);
    assert_eq!(looks(9, [1, 2, 3], 2_001 + KEPT), Answer::Tell);
}

/// A wreck is held until nobody can get it by its wish any longer, and let go once.
#[test]
fn a_wreck_is_held_for_a_while() {
    let all = Holds::<4>::new();
    let gone = |tick, joins| {
        let mut gone = Vec::new();
        all.end(tick, joins, |wreck| gone.push(wreck));
        gone
    };
    assert_eq!(all.add(99, 10), None);
    assert_eq!(all.add(98, 20), None);
    assert!(gone(9 + HELD, false).is_empty());
    assert_eq!(gone(10 + HELD, false), [99]);
    assert!(gone(11 + HELD, false).is_empty());
    // Who joins has no list of them.
    assert_eq!(gone(12 + HELD, true), [98]);
    assert!(gone(20 + HELD, false).is_empty());
}

/// Where there is no room the oldest goes, and nothing else.
#[test]
fn the_oldest_makes_room() {
    let all = Holds::<2>::new();
    assert_eq!(
        [(7, 10), (8, 11), (9, 12), (6, 12)].map(|(wreck, tick)| all.add(wreck, tick)),
        [None, None, Some(7), Some(8)]
    );
    let mut left = Vec::new();
    all.end(13, true, |wreck| left.push(wreck));
    left.sort_unstable();
    assert_eq!(left, [6, 9]);
}
