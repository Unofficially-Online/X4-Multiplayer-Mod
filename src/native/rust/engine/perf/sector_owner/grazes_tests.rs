//! Tests of what the line of a missile without a pilot says.
use x4::Address;

use super::grazes::{HALVES, NONE, Stands, gains, nearest, way};

/// All numbers of a mover are their own places, so each is another one.
fn mover() -> [u32; HALVES] {
    core::array::from_fn(|at| 0x100 + at as u32)
}

/// Where it was shot, when, how fast, and what it gains are its way; what X4 leaves behind three numbers is not.
#[test]
fn a_way_is_all_a_missile_was_shot_with_and_nothing_else() {
    let own = way(&mover(), true);
    let counts = |at: usize| {
        let mut other = mover();
        other[at / 4] ^= 1;
        way(&other, true) != own
    };
    for at in [0x20, 0x28, 0x30, 0x44, 0x58, 0x60, 0x64, 0x80, 0x88, 0x90, 0xa0, 0xa8] {
        assert!(counts(at), "{at:x}");
    }
    for at in [0, 8, 0x2c, 0x3c, 0x5c, 0x68, 0x8c, 0xac] {
        assert!(!counts(at), "{at:x}");
    }
}

/// One that keeps its speed has nothing where another has what it gains, and the sign of a zero is no other place.
#[test]
fn what_is_not_there_does_not_count() {
    let (own, mut other) = (mover(), mover());
    other[0xa0 / 4] ^= 1;
    assert_eq!(way(&other, false), way(&own, false));
    assert_ne!(way(&other, true), way(&own, true));
    let [mut zero, mut below] = [mover(); 2];
    (zero[0x24 / 4], below[0x24 / 4]) = (0, 1 << 31);
    assert_eq!(way(&zero, true), way(&below, true));
}

/// Behind the mover of one that met something there is no way to be read.
#[test]
fn one_that_met_something_flies_no_more() {
    let [stands, keeps, other] = [0x10, 0x20, 0x30].map(Address::new);
    let of = |class| gains(class, [stands, keeps]);
    assert_eq!([of(stands), of(keeps), of(other)], [None, Some(false), Some(true)]);
}

/// Two PCs walk the same bodies in another order and name the same ship.
#[test]
fn the_nearest_is_the_same_in_every_order() {
    let at = |key: u64, x: f32| {
        let mut own = Stands { key, ..NONE };
        own.place[0] = x.to_bits();
        own
    };
    let all = [at(9, 40.0), at(7, 12.0), at(5, -8.0), at(3, 12.0)];
    let place = at(1, 2.0).place;
    assert_eq!(nearest(&place, all.into_iter()).key, 3, "7, 5 and 3 are 10 away");
    assert_eq!(nearest(&place, all.into_iter().rev()).key, 3);
    assert_eq!(nearest(&place, core::iter::empty()), NONE);
}
