//! Tests of who says that a player has come near an offer.
use super::Decides;
use super::come_near::{Found, MOST, whose};

/// Three players.
const ALL: u32 = 0b111;

/// THE FAULT: each PC looked for every player, and a player is somewhere else on each. Now one PC looks for each of them: theirs.
#[test]
fn one_pc_looks_for_each_player() {
    for k in 1..=3 {
        for own in 1..=3 {
            let expected = if own == k { Decides::Here } else { Decides::Elsewhere };
            assert_eq!(whose(k, ALL, own), expected, "player {k} on PC {own}");
        }
    }
}

/// A player whose PC is not there, and a slot nobody can have, are looked after by the first one who is.
#[test]
fn the_first_one_there_looks_for_who_is_away() {
    for k in [1, 4, 8, 0, 40] {
        assert_eq!(whose(k, 0b110, 2), Decides::Here, "player {k}");
        assert_eq!(whose(k, 0b110, 3), Decides::Elsewhere, "player {k}");
    }
    assert_eq!(whose(3, 0b110, 3), Decides::Here);
}

/// Alone, or before anybody is known to be there, X4 does it as ever.
#[test]
fn alone_nobody_tells() {
    assert_eq!(whose(1, 0, 1), Decides::Everyone);
    assert_eq!(whose(2, 0b1, 1), Decides::Everyone);
}

/// What is too much for one look is left for the next.
#[test]
fn a_look_tells_of_so_many() {
    let mut found = Found::new();
    assert!(found.ids().is_empty());
    (1..=MOST as u64 + 3).for_each(|id| found.add(id));
    assert_eq!(found.ids().len(), MOST);
    assert_eq!((found.ids()[0], found.ids()[MOST - 1]), (1, MOST as u64));
}
