//! Somebody at a post begins as this PC's own work in an owned sector, and as X4 does it elsewhere.
use super::starts::{now, seat, seated};

#[test]
fn whoever_sits_down_in_an_owned_sector_begins_with_own_numbers() {
    let [seated_before, had_one_before] = seated();
    let since = || {
        let [seated, had_one] = seated();
        [seated - seated_before, had_one - had_one_before]
    };
    // A sector that is everybody's: as X4 does it, and nobody counts.
    assert_eq!(seat(None, || usize::from(now())), 0);
    assert_eq!(since(), [0, 0]);
    // An owned one: what begins has this PC's own numbers (`now`), and only while X4 is at it.
    assert_eq!(seat(Some(false), || usize::from(now())), 1);
    assert!(!now());
    assert_eq!(since(), [1, 0]);
    // This PC had a script for them already: counted alike, and once more for itself. X4 sets the low byte alone.
    assert_eq!(seat(Some(true), || 0x7ff6_0000_0100), 0x7ff6_0000_0100);
    assert_eq!(since(), [2, 1]);
}
