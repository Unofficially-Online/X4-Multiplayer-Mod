//! Tests of which model flies a player's ship.
use super::hand_models::{Flies, is_choice, looked, steered, who};

/// What X4's function can say (0xd8dc60), and nothing else of its seven models: what it says is made as it is.
#[test]
fn only_what_x4_says_is_a_choice() {
    let said = (-1..8).filter(|&own| is_choice(own));
    assert!(said.eq([0, 2, 5, 6]));
}

/// What a look had put is counted beside what a turn or a crossing put, and nothing twice.
#[test]
fn a_look_counts_what_it_put_alone() {
    let before = steered();
    looked(before);
    looked(before + 1);
    assert_eq!(steered(), before);
}

/// THE FAULT of the first mend of row 627: player 2 walks about in their own ship and X4's pilot flies it. The ship is still theirs by its
/// slot, and that was taken for the helm.
#[test]
fn whose_ship_it_is_does_not_say_who_flies_it() {
    assert_eq!(who(false, 2), Flies::Crew, "its player is aboard and out of the chair");
    assert_eq!(who(false, 0), Flies::Crew, "nobody's ship, and somebody is aboard");
    assert_eq!(
        [who(true, 1), who(true, 2)],
        [Flies::Player(1), Flies::Player(2)],
        "in the chair, or on autopilot there"
    );
    assert_eq!(who(true, 0), Flies::Nobody);
}
