//! Tests of a player's ship that lands or starts where the player is alone.
use super::Decides;
use super::moors::{became, moves};

/// THE FAULT: the ship was told to lie in a dock, and flew again when the record came round to the PC that had told it. That
/// PC put it back into the dock, under the hands of its player.
#[test]
fn a_ship_stays_where_it_is_on_the_pc_that_told_it() {
    assert!(!moves(Decides::Here));
    assert!(moves(Decides::Elsewhere));
    assert!(!moves(Decides::Everyone), "the sector is everybody's again: nothing is told of it");
}

/// The ship is there already: nothing is counted. Elsewhere it goes out of its dock, into one, or from one into
/// another; what X4 did not do, or was not asked for, is counted as failed, wherever the ship lies.
#[test]
fn what_became_of_a_ship_is_counted_once() {
    for lay in [[false, false], [true, true], [true, false], [false, true]] {
        assert_eq!(became(Some(0), lay), [false; 3]);
        assert_eq!(became(Some(-1), lay), [false, false, true]);
        assert_eq!(became(None, lay), [false, false, true]);
    }
    assert_eq!(became(Some(1), [true, false]), [true, false, false], "a start");
    assert_eq!(became(Some(1), [false, true]), [false, true, false], "a landing");
    assert_eq!(became(Some(1), [true, true]), [true, true, false], "from one dock into another");
    assert_eq!(became(Some(1), [false, false]), [false; 3], "from one zone into another");
}
