//! Tests of which ships' mounts are put straight, and how they are counted. The joints themselves are C's (test_aims_of.h), and no
//! test has X4's objects.
use x4::Cell;

use super::far_parts::NEAR;
use super::mounts::{Does, Near, does, leads, near, waits};

/// A ship without joints, with all of them straight, and with one turned.
const NONE: u64 = 0;
const STRAIGHT: u64 = 1;
const TURNED: u64 = 0x5eed;

/// crates2-0595r-a: the fighter was far on both PCs behind the opening, turned on one and straight on the other. Both put it straight
/// before the first of its two bodies has its shape, both count it once, and one alone counts it as turned.
#[test]
fn a_far_ship_is_put_straight_and_counted_once_on_every_pc() {
    for level in [0, 7, 8, NEAR - 1] {
        let bodies =
            |had: u64| [does(level, had, false, true, true), does(level, STRAIGHT, true, true, true)];
        let of = |was_off, counts| Does { puts: true, was_off, counts };
        assert_eq!(bodies(TURNED), [of(true, None), of(false, Some(true))]);
        assert_eq!(bodies(STRAIGHT), [of(false, None), of(false, Some(true))]);
    }
}

/// The bodies of a scene stand in another order on each PC: the one it is counted by may come first.
#[test]
fn the_order_of_its_bodies_does_not_count() {
    let bodies = [does(8, TURNED, true, true, true), does(8, STRAIGHT, false, true, true)];
    assert_eq!(bodies.map(|own| own.was_off), [true, false]);
    assert_eq!(bodies.map(|own| own.counts), [Some(true), None]);
}

/// yardwork522-0595w2-site: the fighter was near on both PCs as its sector opened. Its joints go where they turn to there, and only
/// there: a far one is put straight, what flies under one PC's word is let be, and a ship without joints has nothing to go.
#[test]
fn a_near_ship_is_led_where_its_place_is_everybodys() {
    for (level, had, is_open, is_on, want) in [
        (NEAR, TURNED, true, true, true),
        (11, STRAIGHT, true, true, true),
        (NEAR - 1, TURNED, true, true, false),
        (NEAR, TURNED, false, true, false),
        (NEAR, NONE, true, true, false),
        (NEAR, TURNED, true, false, false),
    ] {
        assert_eq!(leads(level, had, is_open, is_on), want, "{level} {had} {is_open} {is_on}");
    }
}

/// yard551-0595w11-2: three near ships behind one opening. In the first posing all turn home, whatever this PC had their joints at, and
/// in the last one they stand where they turn to; with the switch off both are as they were.
#[test]
fn a_near_ship_turns_home_first_and_stands_last() {
    assert_eq!([true, false].map(|again| near(again, true)), [Near::TurnsHome, Near::Stands]);
    assert_eq!([true, false].map(|again| near(again, false)), [Near::Arrives; 2]);
}

/// Both bodies of a ship are posed, and one with a player's chair in every step between: it waits once, for the first step that was
/// said. Without room one more is not taken.
#[test]
fn a_ship_waits_once_and_no_more_than_there_is_room() {
    let all = [const { Cell::new((0, 0)) }; 2];
    assert!(waits(&all, (7, 30)) && waits(&all, (7, 31)) && waits(&all, (8, 31)));
    assert_eq!(all.each_ref().map(Cell::get), [(7, 30), (8, 31)]);
    assert!(!waits(&all, (9, 31)) && waits(&all, (8, 40)));
}

/// A ship that is near is never put straight, whatever the switch says: that could be seen.
#[test]
fn a_near_ship_is_let_be() {
    for (level, is_on) in [(NEAR, true), (NEAR, false), (11, true)] {
        let own = does(level, TURNED, true, true, is_on);
        assert_eq!(own, Does { puts: false, was_off: false, counts: Some(false) });
    }
}

/// crates2-0595r-b: every PC flew the ship from 4,159 on, and its place was everybody's in 4,447. It is put straight from the first
/// posing on, and counted alone where all PCs count.
#[test]
fn a_far_ship_is_put_straight_where_its_sector_only_flies() {
    for (is_second, had) in [(false, TURNED), (true, TURNED), (true, STRAIGHT)] {
        let own = does(8, had, is_second, false, true);
        assert_eq!(own, Does { puts: true, was_off: had == TURNED, counts: None });
    }
    assert!(!does(NEAR, TURNED, true, false, true).puts);
}

/// Most ships have no such joints, and are in no number.
#[test]
fn a_ship_without_joints_is_in_no_number() {
    for level in [8, NEAR] {
        let own = does(level, NONE, true, true, true);
        assert_eq!((own.was_off, own.counts), (false, None));
    }
}

/// `X4MP_SHIP_MOUNTS=0`, the counter-proof: nothing is put, and a ship that is turned counts once still, not for both of its bodies.
#[test]
fn with_the_switch_off_all_is_counted_and_nothing_is_put() {
    let bodies = [does(8, TURNED, false, true, false), does(8, TURNED, true, true, false)];
    assert_eq!(bodies.map(|own| own.puts), [false, false]);
    assert_eq!(bodies.map(|own| own.was_off), [false, true]);
    assert_eq!(bodies.map(|own| own.counts), [None, Some(true)]);
}
