//! What C says of controllers before the one that steers a ship.
use super::fronts::{all, forget, is_not, off};

/// Each controller that went is counted, and each ship that nothing steers, one that has ended by itself; a new session begins at 0.
#[test]
fn what_went_and_what_stays_are_counted() {
    forget();
    off(6_419, 0x95ad3, 1, false);
    off(6_559, 0x95ad3, 2, true);
    is_not(6_584, 0x95ad3, [0x2c3_f090, 0, 1]);
    is_not(6_590, 0xa2f4d, [0x2c3_f5f0, 0, 3]);
    let last = (Some([6_559, 0x95ad3, 2, 1]), Some([6_584, 0x95ad3, 0x2c3_f090, 0, 1]));
    assert_eq!(all(), ([3, 1, 1], last.0, last.1));
    forget();
    assert_eq!(all(), ([0; 3], None, None));
}
