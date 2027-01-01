//! Tests of what a station's supplies are for everybody.
use super::stores::Thing;
use super::supplied::{Kept, are_apart, covers, more, more_out, on_top, packed, unpacked};

/// `all` of the thing `name`, `out` of them out.
const fn thing(name: u64, all: u32, out: u32) -> Thing {
    Thing { name, all, out }
}

/// No station is gone.
fn none(_: u64) -> bool {
    false
}

/// What somebody carries, what drones they have, and which of them are at home are asked of what was told.
#[test]
fn three_properties_come_from_what_was_told() {
    assert!([0x29, 0x532, 0x48].into_iter().all(covers));
    assert!(![0, 0x28, 0x49, 0x4e9].into_iter().any(covers)); // `supplies` is the same everywhere
}

/// What somebody made alone is what there is more of, and not what went meanwhile.
#[test]
fn only_what_is_new_was_made() {
    let before = [thing(5, 20, 3), thing(6, 1, 0)];
    assert_eq!(more(&before, &before), 0);
    assert_eq!(more(&[thing(5, 22, 3), thing(7, 4, 0)], &before), 6);
    assert_eq!(more(&[thing(5, 19, 3)], &before), 0);
}

/// A station is found with what was kept last, in the sector it was kept with, and no other one.
#[test]
fn a_station_has_what_was_told() {
    let all = Kept::<8>::new();
    let things = [thing(5, 20, 3), thing(6, 1, 0)];
    assert!(all.keep((7, 100), &things, none) && all.keep((8, 200), &[], none));
    assert_eq!(all.of(7, 100).expect("kept").all(), things);
    assert!(all.of(8, 200).expect("kept").all().is_empty());
    assert!(all.of(7, 200).is_none() && all.of(9, 100).is_none() && all.of(0, 0).is_none());
    // It has less now.
    assert!(all.keep((7, 100), &things[1..], none));
    assert_eq!(all.of(7, 100).expect("kept").all(), &things[1..]);
    all.forget(100);
    assert!(all.of(7, 100).is_none() && all.of(8, 200).is_some());
    assert!(!all.keep((0, 100), &things, none));
}

/// With no place left a station that is gone gives its own; else it is said that there is none.
#[test]
fn a_station_that_is_gone_gives_its_place() {
    let all = Kept::<4>::new();
    assert!((1..=4).all(|station| all.keep((station, 100), &[thing(station, 1, 0)], none)));
    assert!(!all.keep((5, 100), &[], none));
    assert!(all.keep((5, 100), &[thing(9, 2, 0)], |station| station == 2));
    assert_eq!(all.of(5, 100).expect("kept").all(), [thing(9, 2, 0)]);
    assert!(all.of(2, 100).is_none() && all.of(3, 100).is_some());
}

/// What X4 made of what was told comes on top of what the owner's station has: three missiles fired stay fired.
#[test]
fn what_x4_makes_comes_on_top() {
    let own = [thing(1, 7, 0), thing(2, 5, 2)];
    let told = [thing(1, 10, 0), thing(2, 5, 0), thing(3, 4, 0)];
    let now = [thing(1, 12, 0), thing(2, 5, 0), thing(4, 1, 0)];
    let all = on_top(&own, &told, &now).expect("few things");
    assert!(!are_apart(all.all(), &[thing(1, 9, 0), thing(2, 5, 2), thing(4, 1, 0)]));
    // Nothing was told otherwise, and nothing made: it is as it was.
    let all = on_top(&own, &told, &told).expect("few things");
    assert!(!are_apart(all.all(), &own));
}

/// A drone in traffic this PC alone has is out for X4 and was not told as out: X4 does not see it out while it looks, takes as
/// many apart as on every PC, and the drone is out behind it as before.
#[test]
fn a_drone_only_this_pc_has_in_the_air_does_not_count() {
    let (here, told) = ([thing(1, 17, 2), thing(2, 4, 4)], [thing(1, 17, 0), thing(2, 4, 4)]);
    assert!(are_apart(&here, &told));
    assert_eq!((more_out(&here, &told), more_out(&told, &here), more_out(&here, &here)), (2, 0, 0));
    let made = [thing(1, 14, 0), thing(2, 4, 4)];
    let all = on_top(&here, &told, &made).expect("few things");
    assert!(!are_apart(all.all(), &[thing(1, 14, 2), thing(2, 4, 4)]));
}

/// A thing there is none of is as good as one nobody names.
#[test]
fn none_of_a_thing_is_nothing() {
    let own = [thing(1, 7, 0)];
    assert!(!are_apart(&own, &[thing(2, 0, 0), thing(1, 7, 0)]));
    assert!(!are_apart(&[thing(2, 0, 0)], &[]));
    assert!(are_apart(&own, &[]) && are_apart(&own, &[thing(1, 7, 1)]) && are_apart(&[], &own));
}

/// The three yes or no of a thing taken apart come back as they were told.
#[test]
fn what_is_taken_apart_keeps_its_marks() {
    for all in 0..8 {
        assert_eq!(packed(unpacked(all)), all);
    }
    assert_eq!((packed([0, 1, 0]), unpacked(5)), (2, [1, 0, 1]));
}
