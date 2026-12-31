//! Why a pilot stood still.
use super::no_way::why;

/// How often in a row stands below, and what was with the target above it.
#[test]
fn the_reason_goes_with_how_often() {
    assert_eq!(why(3, true, false), 3);
    assert_eq!(why(9, true, true), 0x109);
    assert_eq!([why(1, false, false), why(1, false, true)], [0x201; 2]);
}
