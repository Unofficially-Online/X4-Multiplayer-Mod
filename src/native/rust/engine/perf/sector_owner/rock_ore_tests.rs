//! Tests of what a rock has left that a player mines by hand.
extern crate std;

use std::vec::Vec;

use super::Decides;
use super::passing;
use super::records::{DOORS, ORE};
use super::rock_ore::{Left, Rocks, holds_back};

/// The word has one door, and no other word about the rock passes it in the line.
#[test]
fn the_word_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&ORE)).count(), 1);
    assert_eq!(passing::names_at(ORE), Some(1));
}

/// THE FAULT: a rock mined under its owner was full on the other PC, which makes it out of its own field when it comes near.
/// The last word of a rock stands, however long it is until the rock is made, and says nothing of any other.
#[test]
fn a_rock_has_what_was_said_last() {
    let left = Left::<4>::new();
    assert_eq!(left.of(7), None);
    left.notes(7, 900);
    left.notes(8, 50);
    left.notes(7, 640);
    assert_eq!([left.of(7), left.of(8), left.of(9)], [Some(640), Some(50), None]);
    // One without any ore is told as such.
    left.notes(8, 0);
    assert_eq!(left.of(8), Some(0));
}

/// A word that waits holds a rock's places back at its owner alone: where every PC works the rock out, the others know
/// nothing of the word and give it its places.
#[test]
fn only_an_owner_holds_places_back() {
    let all = [Decides::Here, Decides::Everyone, Decides::Elsewhere];
    assert_eq!(all.map(|whose| holds_back(whose, || true)), [true, false, false]);
    assert!(!all.into_iter().any(|whose| holds_back(whose, || false)));
}

/// Without room the rock that was told first is forgotten, on every PC the same one, and no other.
#[test]
fn the_first_rock_makes_room() {
    let left = Left::<4>::new();
    let full = [1, 2, 3, 4, 5].map(|name| left.notes(name, 10 * name as u32));
    assert_eq!(full, [false, false, false, false, true]);
    assert_eq!(left.of(1), None);
    assert!((2..=5).all(|name| left.of(name) == Some(10 * name as u32)));
}

/// Whoever joins has the same words, and forgets the same rock next, also when some were forgotten before.
#[test]
fn whoever_joins_has_them_all() {
    let left = Left::<4>::new();
    (1..=6).for_each(|name| _ = left.notes(name, 10 * name as u32));
    let words = [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|at| left.word(at));
    assert_eq!(
        words,
        [3, 30, 4, 40, 5, 50, 6, 60].map(Some).into_iter().chain([None]).collect::<Vec<_>>()[..]
    );
    assert_eq!(left.words(), 8);
    let joined = Left::<4>::new();
    words.chunks(2).for_each(|own| {
        if let &[Some(name), Some(much)] = own {
            joined.notes(name, much as u32);
        }
    });
    assert!([&left, &joined].into_iter().all(|own| own.notes(7, 70)));
    assert!((1..=7).all(|name| left.of(name) == joined.of(name)));
}

/// The row of a sector's rocks: alike in whichever order a PC has them, with the same names and otherwise if one has more in it.
#[test]
fn the_rocks_of_a_sector_are_one_number() {
    let of = |rocks: &[(u64, u32)]| {
        let mut all = Rocks::default();
        rocks.iter().for_each(|&(key, much)| all.adds(key, much));
        all
    };
    assert_eq!(of(&[(7, 100), (8, 40)]), of(&[(8, 40), (7, 100)]));
    assert_ne!(
        of(&[(7, 100), (8, 40)]),
        of(&[(7, 40), (8, 100)]),
        "the same names and as much ore, but not where it was"
    );
    assert_ne!(of(&[(7, 100)]), of(&[(7, 100), (8, 0)]));
}
