//! See `builders`. Without X4: only whose turn it is, and when a question is over.
use super::builders::{Question, SHIPS, question};

/// One owner after the other asks, in the order the site asked their ships, until none is left.
#[test]
fn one_owner_after_the_other_asks_its_ships() {
    let own = Question::new();
    assert!(!own.is_open());
    own.begin(7, 70, 100);
    for (ship, owner) in [(11, 2), (12, 1), (13, 2), (14, 3)] {
        assert!(own.add(ship, owner));
    }
    assert_eq!(own.turn(), 2);
    assert!(own.ships_of(2).eq([11, 13]));
    assert!(!own.has_none(2));
    assert_eq!(own.turn(), 1);
    assert!(own.ships_of(1).eq([12]));
    assert!(!own.has_none(1));
    assert_eq!(own.turn(), 3);
    assert!(own.has_none(3));
    assert!(!own.is_open());
}

/// A site asks many ships in one step, which is one question; behind its rest it asks anew, and nothing of the last one counts.
#[test]
fn a_site_that_asks_again_has_a_new_question() {
    let all = [const { Question::new() }; 2];
    let first = question(&all, 7, 70, 100).expect("a question");
    assert!(first.add(11, 2));
    assert!(core::ptr::eq(first, question(&all, 7, 70, 100).expect("the same")));
    assert!(first.add(12, 1));
    assert!(!first.has_none(2));
    let again = question(&all, 7, 70, 1_300).expect("a new one");
    assert!(core::ptr::eq(first, again));
    assert_eq!((again.turn(), again.ships_of(2).count()), (0, 0));
    assert!(again.add(11, 2));
    assert_eq!(again.turn(), 2);
}

/// Each site has its own question. One too many finds no place, and takes none from another.
#[test]
fn a_question_too_many_finds_no_place() {
    let all = [const { Question::new() }; 2];
    assert!(question(&all, 7, 70, 100).is_some_and(|own| own.add(11, 1)));
    assert!(question(&all, 8, 80, 100).is_some_and(|own| own.add(12, 2)));
    assert!(question(&all, 9, 90, 100).is_none());
    all[0].end();
    assert!(question(&all, 9, 90, 101).is_some_and(|own| own.add(13, 1)));
    assert_eq!((all[0].turn(), all[1].turn()), (1, 2));
}

/// More ships than there is room for are left out, the others are asked.
#[test]
fn ships_without_room_are_left_out() {
    let own = Question::new();
    own.begin(7, 70, 100);
    let added = (0..SHIPS as u64 + 3).filter(|&ship| own.add(ship + 1, 1)).count();
    assert_eq!((added, own.ships_of(1).count()), (SHIPS, SHIPS));
}
