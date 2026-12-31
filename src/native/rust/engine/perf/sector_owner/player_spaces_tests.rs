//! The first zone on the way up from what a player's ship was told to hang on.
use super::player_spaces::first_from;

/// What each thing hangs on: a chair on a ship, a ship in a zone, that in a sector; another zone in the same sector.
const OVER: [Option<usize>; 6] = [Some(1), Some(2), Some(4), Some(4), Some(5), None];
/// The zones.
const ZONES: [usize; 2] = [2, 3];

fn zone_from(from: Option<usize>) -> Option<usize> {
    first_from(from, |at| OVER[at], |at| ZONES.contains(&at))
}

#[test]
fn a_player_is_in_the_zone_their_ship_was_told_in() {
    assert_eq!(zone_from(OVER[0]), Some(2), "as it hangs here");
    assert_eq!(zone_from(Some(3)), Some(3), "as it was told: the zone itself is the first");
}

#[test]
fn who_was_told_in_no_zone_is_in_none() {
    assert_eq!(zone_from(Some(4)), None);
    assert_eq!(zone_from(None), None);
}

#[test]
fn a_ring_ends() {
    assert_eq!(first_from(Some(0), |at: usize| Some(1 - at), |_| false), None);
}
