//! Tests of `compared`.
use super::compared::has_owner;

/// Player 1 is in a sector of its own, player 2 in one that is nobody's, player 3 in one of player 1's.
#[test]
fn a_player_is_apart_where_somebody_owns_the_place() {
    let owner = |key: u64| u32::from(key == 70 || key == 90);
    let sectors = [(1, 70), (2, 80), (3, 90)];
    assert_eq!([1, 2, 3].map(|slot| has_owner(&sectors, slot, owner)), [true, false, true]);
    // Nobody knows where player 4 is: every PC compares the same nothing.
    assert!(!has_owner(&sectors, 4, owner));
}
