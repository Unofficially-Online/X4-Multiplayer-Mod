//! What is told of things that are not whole, how it is written and read again, and the number a look has of them (`wounds`). What
//! X4 says of a thing and sets is not tested: no test has X4's objects.
extern crate std;

use std::vec::Vec;

use super::forts;
use super::wounds::{Has, Wound, in_order, is_piece, lay, name_of, number_of, read};

/// The sector two fleets fight in,
const SECTOR: u64 = 0x4_fa79;
/// and two modules of its station.
const DOCK: u64 = 0x4_fc71;
const TOWER: u64 = 0x4_fca7;

/// A module of 1,000 hull at most that has `hull` left, with shields of 200 at most and `left` of these since the time 7.
fn module(hull: f64, left: f64) -> Has {
    let is_full = left == 200.0;
    let since = if is_full { 0 } else { 7.0f64.to_bits() };
    let shields = [left.to_bits(), since, 200.0f64.to_bits()];
    Has { hull, most: 1000.0, shields, full: 200.0, are_full: is_full }
}

/// The same as it is told.
fn told(key: u64, hull: f64, left: f64) -> Wound {
    module(hull, left).wound(key).unwrap()
}

#[test]
fn a_whole_thing_is_not_told_and_every_other_is() {
    assert_eq!(module(1000.0, 200.0).wound(DOCK), None);
    // What no look had seen: less hull behind full shields, by however little.
    assert!(module(999.999_999, 200.0).wound(DOCK).is_some());
    assert!(module(1000.0, 150.0).wound(DOCK).is_some());
    // No shields are full ones, and what has no hull is whole as it is.
    let bare = Has { hull: 5.0, most: 5.0, shields: [0; 3], full: 0.0, are_full: true };
    assert_eq!(bare.wound(DOCK), None);
    assert_eq!(Has { hull: 3.0, most: 0.0, ..bare }.wound(DOCK), None);
    assert_eq!(Has { hull: 3.0, ..bare }.wound(DOCK), Some([DOCK, 3.0f64.to_bits(), 0, 0, 0]));
}

/// One that is hurt here and that the owner did not tell is made whole: then it is not told either.
#[test]
fn whole_is_what_is_not_told() {
    let hurt = module(400.0, 0.0);
    let [key, hull, left, since, most] = hurt.whole(DOCK);
    assert_eq!((key, f64::from_bits(hull)), (DOCK, 1000.0));
    let healed = Has { hull: f64::from_bits(hull), shields: [left, since, most], are_full: true, ..hurt };
    assert_eq!(healed, module(1000.0, 200.0));
    assert_eq!(healed.wound(DOCK), None);
    let without = Has { hull: 3.0, most: 0.0, shields: [0; 3], full: 0.0, are_full: true };
    assert_eq!(without.whole(DOCK), [DOCK, 3.0f64.to_bits(), 0, 0, 0]);
    // Shields that something makes stronger are full with more than the most their kind has.
    let stronger = Has { full: 260.0, ..hurt };
    assert_eq!(stronger.whole(DOCK)[2..], [260.0f64.to_bits(), 0, 200.0f64.to_bits()]);
}

/// Nothing is raised from the dead, and nothing is shot to pieces here.
#[test]
fn what_is_gone_on_one_pc_alone_is_left() {
    assert!(module(400.0, 0.0).can_be(&told(DOCK, 300.0, 0.0)));
    assert!(module(0.0, 0.0).can_be(&told(DOCK, 0.0, 10.0)));
    assert!(!module(0.0, 0.0).can_be(&told(DOCK, 300.0, 0.0)));
    assert!(!module(400.0, 0.0).can_be(&told(DOCK, 0.0, 0.0)));
    let other = Has { shields: [0, 0, 250.0f64.to_bits()], ..module(400.0, 0.0) };
    assert!(!other.can_be(&told(DOCK, 300.0, 0.0)));
}

/// Each PC meets the things in an order of its own.
#[test]
fn another_hull_is_another_number_and_another_order_is_not() {
    let [dock, tower] = [told(DOCK, 400.0, 0.0), told(TOWER, 1000.0, 20.0)];
    let of = |mut all: Vec<Wound>| number_of(in_order(&mut all));
    assert_eq!(of([dock, tower].to_vec()), of([tower, dock].to_vec()));
    let numbers =
        [of([dock, tower].to_vec()), of([told(DOCK, 399.0, 0.0), tower].to_vec()), of([dock].to_vec())];
    assert!(numbers[0] != numbers[1] && numbers[0] != numbers[2] && numbers[1] != numbers[2]);
    // Nothing is hurt: never the number of what could not be read.
    assert!(numbers.into_iter().chain([number_of(&[])]).all(|own| own != 0));
}

#[test]
fn a_piece_is_read_as_it_was_written() {
    let all = [told(DOCK, 400.0, 0.0), told(TOWER, 1000.0, 20.0)];
    let mut room = [0; 16 + 2 * 40];
    assert_eq!(lay(&mut room, SECTOR, &all), Some(room.len()));
    let (key, things) = read(&room).unwrap();
    assert_eq!((key, things.collect::<Vec<_>>()), (SECTOR, all.to_vec()));
    assert_eq!(lay(&mut room[..95], SECTOR, &all), None);
    // A sector in which all is whole at its owner has a piece, too. A cut one and another kind's are none.
    let mut empty = [0; 16];
    assert_eq!(lay(&mut empty, SECTOR, &[]), Some(16));
    assert!(is_piece(&empty) && !is_piece(&empty[..15]));
    assert!(!is_piece(&room[..room.len() - 8]) && !is_piece(&[]));
    assert!(!super::adrift::is_piece(&empty));
    empty[0] ^= 1;
    assert!(!is_piece(&empty));
}

/// The sector stands in a look's list twice: for what drifts and for what is hurt.
#[test]
fn the_name_is_no_other_ones() {
    assert_ne!(name_of(SECTOR), SECTOR);
    assert_ne!(name_of(SECTOR), forts::name_of(SECTOR));
    assert_eq!(name_of(name_of(SECTOR)), SECTOR);
}
