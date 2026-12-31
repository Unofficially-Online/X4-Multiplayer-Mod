//! Tests of a ship that is put once more while its sector goes on.
use super::resumes::{is_anothers, sum};

/// A ship with a player aboard is put when that player's own PC told it, and else never; one with nobody aboard always.
#[test]
fn a_players_ship_is_put_by_their_own_word_alone() {
    assert!(!is_anothers(0, None) && !is_anothers(0, Some(1)), "nobody is aboard");
    assert!(is_anothers(0b10, None) && is_anothers(0b10, Some(1)), "somebody else tells");
    assert!(!is_anothers(0b10, Some(2)) && !is_anothers(0b1010, Some(4)), "their own word");
}

/// The number all PCs compare is another one when a ship, its step, how many began aboard or the order is another.
#[test]
fn the_sum_tells_every_ship_and_who_began() {
    let one = sum(0, 7, 100, 3);
    for other in [sum(0, 8, 100, 3), sum(0, 7, 101, 3), sum(0, 7, 100, 2), sum(1, 7, 100, 3)] {
        assert_ne!(one, other);
    }
    assert_ne!(sum(sum(0, 1, 5, 3), 2, 5, 4), sum(sum(0, 2, 5, 4), 1, 5, 3));
}
