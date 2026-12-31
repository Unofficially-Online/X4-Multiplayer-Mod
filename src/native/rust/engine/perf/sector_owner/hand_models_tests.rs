//! Tests of which model flies a player's ship.
use super::hand_models::{is_choice, looked, steered};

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
