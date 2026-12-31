//! What a record says of a mark on an abandoned ship, whose turn it is to lay one, and what the threads of a fight note.
extern crate std;

use std::vec::Vec;

use super::Decides;
use super::claim_marks::{Notes, OFF, Place, Turn, is_off_told, turn};
use super::passing::names_at;
use super::records::{DOORS, MARK};

/// A mark 12.5 m in front of its ship, turned by a right angle.
const AT: Place = Place([1.25, -3.5, 12.5, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);

/// The record names the ship and nothing else, and one part does it.
#[test]
fn its_record_names_the_ship_and_has_one_door() {
    assert_eq!(names_at(MARK), Some(0b1));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&MARK)).count(), 1);
}

/// Every PC makes the place out of what was told, the owner too, and it is the one X4 found: the metres to the last bit, the
/// turn as well as anybody sees it.
#[test]
fn every_pc_has_the_same_place() {
    let says = AT.says().expect("a place in the world");
    let own = Place::of(&says);
    assert_eq!(own.0[..4], AT.0[..4]);
    for (own, x4s) in own.0.iter().zip(&AT.0) {
        assert!((own - x4s).abs() < 1e-4, "{own} for {x4s}");
    }
    assert_eq!(Place::of(&says), own);
    assert_ne!(says[0], OFF[0]);
}

/// A place X4 did not find is not told.
#[test]
fn no_place_no_word() {
    for bad in [f32::NAN, f32::INFINITY] {
        let mut own = AT;
        own.0[1] = bad;
        assert_eq!(own.says(), None);
    }
}

/// Only the owner tells, and only of a ship the others know; where everybody works the sector out X4 does it.
#[test]
fn one_pc_tells_and_nobody_lays_one_alone() {
    assert_eq!([false, true].map(|known| turn(Decides::Everyone, known)), [Turn::Now; 2]);
    assert_eq!([false, true].map(|known| turn(Decides::Here, known)), [Turn::Waits, Turn::Tells]);
    assert_eq!([false, true].map(|known| turn(Decides::Elsewhere, known)), [Turn::Another; 2]);
}

/// X4 asks to take the marks off every ship that is no longer near: told is only what a PC would do in the record's step.
#[test]
fn a_ship_without_a_mark_or_still_free_is_not_told() {
    let told = [(false, false), (false, true), (true, true)].map(|(has, free)| is_off_told(has, free));
    assert_eq!(told, [false; 3]);
    assert!(is_off_told(true, false));
}

/// Several threads note ships in one step: each comes out once and whole, and what found no place is said so.
#[test]
fn what_the_threads_note_comes_out_once_and_whole() {
    const EACH: u64 = 2_000;
    static NOTED: Notes<8> = Notes::new();
    let threads = [1u64, 2, 3].map(|first| {
        std::thread::spawn(move || {
            for ship in (0..EACH).map(|nth| nth * 4 + first) {
                while !NOTED.add(ship, &[ship ^ 1, ship ^ 2, ship ^ 3, ship ^ 4]) {
                    std::thread::yield_now();
                }
            }
        })
    });
    let mut all = Vec::new();
    while all.len() < 3 * EACH as usize {
        NOTED.take(|ship, says| {
            assert_eq!(says, [ship ^ 1, ship ^ 2, ship ^ 3, ship ^ 4]);
            all.push(ship);
        });
        std::thread::yield_now();
    }
    threads.into_iter().for_each(|own| own.join().expect("a thread that notes"));
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 3 * EACH as usize);
    let mut left = 0;
    NOTED.take(|_, _| left += 1);
    assert_eq!(left, 0);
}

/// There is an end to the room, and it says so.
#[test]
fn a_full_list_says_so() {
    let own = Notes::<2>::new();
    assert_eq!([7, 8, 9].map(|ship| own.add(ship, &OFF)), [true, true, false]);
    own.take(|_, says| assert_eq!(says, OFF));
    assert!(own.add(9, &OFF));
}
