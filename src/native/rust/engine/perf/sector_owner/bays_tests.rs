//! Who goes free when a bay ends.
use super::bays::Bay;

/// A bay as X4 looks at it.
const fn bay(is_open: bool, keeps: bool, state: u32, is_left: bool) -> Bay {
    Bay { is_open, keeps, state, is_left }
}

/// Out of a hold nobody goes, whatever moves there.
#[test]
fn a_hold_goes_down_with_all_in_it() {
    for state in 0..8 {
        for (keeps, is_left) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(!bay(false, keeps, state, is_left).lets_go());
        }
    }
}

/// From an open bay every ship goes, but one that lies still where X4 keeps those.
#[test]
fn an_open_bay_keeps_only_who_lies_still_in_it() {
    for state in 0..8 {
        assert!(bay(true, false, state, false).lets_go());
        assert!(bay(true, true, state, true).lets_go());
        assert_eq!(bay(true, true, state, false).lets_go(), state == 2 || state == 6);
    }
}
