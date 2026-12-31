//! The rooms of what X4 has just looked at: which of them get another level. X4's own part runs in the game only.
use super::rooms_anew::{Fate, fate, has_somebody};

/// THE FAULT: a bridge its player had left kept the level of a room with somebody in it, on one PC alone.
#[test]
fn a_room_gets_the_level_x4_works_out_now() {
    assert_eq!(fate(false, 11, 9), Fate::IsSet);
    assert_eq!(fate(false, 9, 11), Fate::IsSet);
}

/// X4 may tell a room anew that has its level already, and what comes of that would be on one PC alone.
#[test]
fn a_room_that_has_its_level_is_let_be() {
    assert_eq!(fate(false, 9, 9), Fate::Stays);
    assert_eq!(fate(true, 11, 11), Fate::Stays);
}

/// A pad gets its bodies anew with a new level, and with them a shared number.
#[test]
fn a_landing_pad_is_never_set() {
    assert_eq!(fate(true, 11, 9), Fate::IsCounted);
}

/// Near is what the ship says of all its rooms. Only the two levels above it say that somebody is in a room, or in the next one.
#[test]
fn only_a_room_with_somebody_in_it_or_beside_it_is_counted() {
    assert_eq!([8, 9, 10, 11].map(has_somebody), [false, false, true, true]);
}
