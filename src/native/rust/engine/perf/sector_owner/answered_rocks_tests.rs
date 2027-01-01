//! Tests of who makes a rock that was told, and of the two notes about it.
use super::answered_rocks::{makes, telling};

/// Whoever did not tell it makes it. Who told it had it, but for a rock it told as an answer.
#[test]
fn who_answers_makes_it_too() {
    for (is_theirs, is_rocks) in [(false, false), (false, true), (true, false), (true, true)] {
        assert!(makes(false, is_theirs, is_rocks));
    }
    assert!(makes(true, true, true), "it may have gone back into its field since");
    assert!(!makes(true, false, true), "an owner's own: he says that it is gone");
    assert!(!makes(true, true, false), "a wreck does not go back");
}

/// That a rock was asked for is no note that it was told, and no other thing's.
#[test]
fn asking_is_not_telling() {
    let (rock, other) = (0xffff_ff81_ff8a_718c, 0x8021_593c_be32_2974);
    assert!(telling(rock) != rock && telling(other) != other && telling(rock) != telling(other));
    assert_eq!(telling(telling(rock)), rock);
}
