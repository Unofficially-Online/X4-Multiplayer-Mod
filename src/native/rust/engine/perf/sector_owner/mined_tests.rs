//! Tests of where a mined rock lay.
extern crate std;

use std::vec::Vec;

use super::flown::{flight_in, numbers_of};
use super::mined::{Rock, centimetres, is_heard, of};
use super::passing;
use super::records::{DOORS, MINED};
use super::told::Flight;

/// At `x`, 20, 30.
fn at(x: f32) -> Flight {
    let mut pose = Flight::MIDDLE;
    [pose[0], pose[1], pose[2]] = [x, 20.0, 30.0];
    Flight { pose, speed: [0.0; 8], parent: 0, duty: 0, dock: 0 }
}

/// The record has one door, and the rock's end can not pass it in the line.
#[test]
fn the_place_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&MINED)).count(), 1);
    assert_eq!(passing::names_at(MINED), Some(1));
}

/// THE FAULT: the place was told of the rocks that end for the reason 1, of which no script hears, and of no other.
#[test]
fn the_rocks_scripts_hear_of_are_told() {
    let heard = (0..0x18).filter(|&reason| is_heard(reason)).collect::<Vec<_>>();
    assert_eq!(heard, [0, 2, 5, 6, 7, 8, 9, 0xa, 0xb, 0xe, 0xf, 0x15, 0x16, 0x17]);
}

/// The place goes through the record to the last bit: the owner's scripts go by the same numbers as the others'.
#[test]
fn a_place_is_the_same_for_all() {
    let numbers = numbers_of([7, 9, 9], &at(-141_393.27), 12_372).unwrap();
    assert_eq!(numbers[..3], [7, 9, 9]);
    assert_eq!(flight_in(&numbers).pose[..3], [-141_393.27, 20.0, 30.0]);
}

/// Of two words about one rock the last one counts, and no other rock has it.
#[test]
fn the_last_word_about_a_rock_counts() {
    let rock = |key, x| Rock { key, sector: 9, at: at(x) };
    let all = Vec::from([rock(7, 1.0), rock(8, 2.0), rock(7, 3.0), rock(0, 4.0)]);
    let of = |key| of(all.iter().copied(), key).map(|rock| rock.at.pose[0]);
    assert_eq!((of(7), of(8), of(5), of(0)), (Some(3.0), Some(2.0), None, None));
}

/// How far it lay from there.
#[test]
fn it_lay_so_far_away() {
    assert_eq!(centimetres([13.0, 24.0, 30.0], &at(10.0)), 500);
    assert_eq!(centimetres([10.0, 20.0, 30.0], &at(10.0)), 0);
}
