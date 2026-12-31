//! The numbers that must be the same on every PC hang on the things and their zones alone, not on what a PC's copy had.
use super::copied::{answered, counts, forget};

/// A ship, a station, and the zone of both.
const SHIP: u64 = 0x5_2653;
const STATION: u64 = 0x5_32f4;
const ZONE: u64 = 0x5_3200;

/// One PC's copy had the ship elsewhere, and it asked in the other order: the same two numbers. A ship in another zone, or a
/// question in a sector with an owner, is told apart.
#[test]
fn the_answers_count_not_the_copies() {
    let of = |all: &[(bool, u64, u64, bool)]| {
        forget();
        all.iter().for_each(|&(is_all, thing, zone, is_apart)| answered(is_all, [thing, zone], is_apart));
        counts()
    };
    let one = of(&[(true, SHIP, ZONE, false), (true, STATION, ZONE, false)]);
    let other = of(&[(true, STATION, ZONE, false), (true, SHIP, ZONE, true)]);
    assert_eq!(one[..2], other[..2]);
    assert_eq!((one[0], one[2], other[2]), (2, 0, 1));
    let elsewhere = of(&[(true, SHIP, ZONE + 1, false), (true, STATION, ZONE, false)]);
    assert_ne!(one[1], elsewhere[1]);
    assert_eq!(of(&[(false, SHIP, ZONE, true)]), [0, 0, 1]);
    forget();
    assert_eq!(counts(), [0; 3]);
}
