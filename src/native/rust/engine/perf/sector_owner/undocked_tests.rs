//! Tests of the test line about ships that leave their docks.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::{jolt_body, jolt_motion_properties, physics_body_record};

use super::undocked::{Flown, Looks, Ship, Stands, highest, looks, place_words, short, words};

/// What moves a ship once it flies, as in X4's file of 9.00.
const FLIES: u32 = 0x2c5_1158;
const LIES: Stands = Stands(0b0_0011);

/// A ship that lay in its dock when its sector opened in 6,319.
fn frigate() -> Ship {
    Ship { key: 0x8002_fce0_c5a0_e62e, opened: 6_319, ..Ship::NONE }
}

/// It has a line at first and whenever something is otherwise, then one in each of 30 steps, and then its place is free.
#[test]
fn a_ship_has_thirty_lines_from_the_step_it_is_let_go() {
    let (ship, line) = frigate().behind(6_319, true, (0, LIES));
    assert_eq!(line, Some(0));
    let (ship, line) = ship.behind(6_320, true, (0, LIES));
    assert_eq!(line, None);
    let (mut ship, line) = ship.behind(6_335, true, (0, Stands(LIES.0 | 4)));
    assert_eq!(line, Some(0));
    for tick in 6_666..6_696 {
        assert_ne!(ship, Ship::NONE);
        let (next, line) = ship.behind(tick, false, (FLIES, Stands(0b1001)));
        assert_eq!(line, Some(tick - 6_665));
        ship = next;
    }
    assert_eq!(ship, Ship::NONE);
}

/// One that is let go in the last of the 2,000 steps has all its lines; one that lies there still is not looked at any longer.
#[test]
fn nobody_waits_for_a_ship_for_ever() {
    let (ship, _) = frigate().behind(6_319, true, (0, LIES));
    let (late, line) = ship.behind(8_319, false, (FLIES, LIES));
    assert_eq!((late.left, line), (8_319, Some(1)));
    assert_eq!(late.behind(8_320, false, (FLIES, LIES)).1, Some(2));
    assert_ne!(ship.behind(8_319, true, (0, LIES)).0, Ship::NONE);
    assert_eq!(ship.behind(8_320, true, (0, LIES)), (Ship::NONE, None));
}

/// Ships are looked for in the step of the opening, then each 100 steps, 2,000 long, and from then on beside players alone.
#[test]
fn ships_that_come_into_a_dock_later_are_found() {
    assert_eq!(looks(5_331, 0), Looks::All);
    let found: std::vec::Vec<u64> =
        (5_332..=7_331).filter(|&tick| looks(tick, 5_331) == Looks::All).collect();
    assert_eq!((found.len(), found[0], found[19]), (20, 5_431, 7_331));
    assert_eq!(looks(5_800, 5_331), Looks::Nobody);
    assert_eq!(looks(7_332, 5_331), Looks::Nobody);
    // Those beside a player every 20 steps, long behind the opening, too.
    assert_eq!([5_351, 7_351, 12_571].map(|tick| looks(tick, 5_331)), [Looks::Beside; 3]);
}

/// A ship 2 cm off, one that lies otherwise, one that flies otherwise and one that hangs on another thing are another line each, and
/// only in the word that says so.
#[test]
fn where_a_ship_is_is_told_to_the_last_bit() {
    let (mut pose, mut speed) = ([0.0; 16], [0.0; 8]);
    pose[..3].copy_from_slice(&[-13_812.35, 188.92, 18_780.137]);
    pose[4] = 1.0;
    speed[..3].copy_from_slice(&[17.94, 4.22, -33.98]);
    let all = place_words(&pose, &speed, 0xa95);
    let unlike = |own: [u64; 8]| (0..8).filter(|&at| own[at] != all[at]).collect::<std::vec::Vec<_>>();
    assert_eq!(unlike(place_words(&pose, &speed, 0xa95)), []);
    let mut other = pose;
    other[0] += 0.0195;
    assert_eq!(unlike(place_words(&other, &speed, 0xa95)), [0]);
    other = pose;
    other[4] = 0.999;
    assert_eq!(unlike(place_words(&other, &speed, 0xa95)), [1]);
    speed[5] = 0.1;
    assert_eq!(unlike(place_words(&pose, &speed, 0xa95)), [3]);
    speed[5] = -0.0;
    assert_eq!(unlike(place_words(&pose, &speed, 0xa9a)), [4]);
    [pose[3], pose[7], speed[3], speed[7]] = [7.0; 4];
    assert_eq!(unlike(place_words(&pose, &speed, 0xa95)), []);
}

/// An autopilot that flew one step more, one that waits, one that found no way and one with another model are another word each.
#[test]
fn a_step_more_of_the_autopilot_is_told() {
    let own = Flown { time: 0.45, over: 0.01, model: 0x2c5_2000, ..Flown::default() };
    let all = own.words();
    let unlike =
        |other: Flown| (0..3).filter(|&at| other.words()[at] != all[at]).collect::<std::vec::Vec<_>>();
    assert_eq!(unlike(own), []);
    assert_eq!(unlike(Flown { time: 0.50, ..own }), [0]);
    assert_eq!(unlike(Flown { waits: [true, false], ..own }), [1]);
    assert_eq!(unlike(Flown { over: 0.0, ..own }), [2]);
    assert_eq!(Flown { waits: [true; 2], counts: [3, 0x1_0002], ..own }.words()[1], 0xffff_0003_0003);
    assert_eq!(Flown::default().words(), [0; 3]);
}

/// Words of X4's memory that stay for good, all 0.
fn block() -> Address {
    Address::new(Box::leak(Box::<[u64; 32]>::new([0; 32])).as_mut_ptr().expose_provenance())
}

/// A body that sleeps on one PC and is awake on the other is another number, and so is one X4 holds, and none at all.
#[test]
fn a_body_that_sleeps_is_told_from_one_that_does_not() {
    let [record, body, motion] = [(); 3].map(|()| block());
    record.offset(physics_body_record::proposed::DYNAMIC.offset).store_plain(1_u8);
    body.offset(jolt_body::proposed::MOTION_PROPERTIES).store_plain(motion);
    let place = motion.offset(jolt_motion_properties::proposed::JOLT_MOTION_ACTIVE_INDEX);
    place.store_plain(17_u32);
    assert_eq!(Stands::of(record, body, false), Stands(0b0_1001));
    place.store_plain(u32::MAX);
    assert_eq!(Stands::of(record, body, true), Stands(0b1_1101));
    record.offset(0x39).store_plain(1_u8);
    assert_eq!(Stands::of(record, body, false), Stands(0b0_1111));
    assert_eq!(Stands::of(Address::NULL, Address::NULL, false), Stands(0));
    // A record whose body nobody finds sleeps, too: nothing of it moves.
    assert_eq!(Stands::of(record, Address::NULL, false), Stands(0b0_1111));
}

/// A ship X4 flew in full last while nobody is near it, as one that flew into its dock itself may be, is another number than one
/// that was put there, and so is every nearness. None of them is the number of a ship nobody has looked at.
#[test]
fn a_ship_flown_in_full_last_is_told_from_one_that_was_not() {
    let stands = Stands(0b0_0011);
    assert_eq!(stands.near(false, 0), stands);
    assert_eq!(stands.near(true, 0), Stands(0b10_0011));
    assert_eq!(stands.near(true, 9), Stands(0x9_0023));
    assert_ne!(Stands(0x1f).near(true, -1), Stands::UNSEEN);
}

/// Every number has its half of its own.
#[test]
fn each_number_of_a_line_has_its_place() {
    let own = words(Stands(9), [1, 2, 3], [4, 5, 6], [7, 8, 10], [11, 12, 13, 14]);
    let two = |low: u64, high: u64| low | high << 32;
    assert_eq!(own, [two(9, 11), two(1, 2), two(3, 12), two(4, 5), two(6, 10), two(7, 8), 13, 14]);
}

/// Four numbers in one: a reader sees which of them is otherwise.
#[test]
fn each_of_four_numbers_has_its_16_bits() {
    assert_eq!(short([0xffff_0001, 0x2, 0xabc_0003, 0x4]), 0x0004_0003_0002_0001);
}

/// Of several engines the latest times and the furthest ramps count, in whatever order they come.
#[test]
fn the_highest_of_all_engines_counts() {
    let [early, late] = [331.25_f64, 332.95].map(f64::to_bits);
    let [none, full] = [0.0_f32, 1.0].map(|own| u64::from(own.to_bits()));
    let engines = [[full, none, early, late], [none, full, late, early]];
    assert_eq!(highest(engines.into_iter()), [full, full, late, late]);
    assert_eq!(highest(engines.into_iter().rev()), highest(engines.into_iter()));
    assert_eq!(highest([].into_iter()), [0; 4]);
}
