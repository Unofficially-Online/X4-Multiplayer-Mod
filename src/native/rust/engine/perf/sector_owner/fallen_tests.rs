//! What falls out of a thing that breaks has numbers of this PC's own where the thing's sector has an owner.
use x4::Address;
use x4::data::{sector, zone};

use super::fallen::{CLUSTER, How, digits, how, lies};
use super::local;

/// THE FAULT, by what test-goon-0507 did in step 26,680: a rock in an owner's sector broke while X4 was at nothing that belongs to
/// such a sector, and its pieces took shared numbers on one PC alone.
#[test]
fn the_sector_of_the_thing_says_whose_numbers() {
    assert_eq!(
        how(true, true, true, false),
        How::Put,
        "X4 is at something else: the pieces are this PC's own all the same"
    );
    assert_eq!(
        how(true, true, true, true),
        How::Own,
        "X4 came there by the thing itself: nothing is changed"
    );
    for is_own in [false, true] {
        assert_eq!(how(true, true, false, is_own), How::Common, "everybody works that sector out");
        for lies in [false, true] {
            assert_eq!(how(false, lies, true, is_own), How::Nothing);
            assert_eq!(how(false, lies, false, is_own), How::Nothing);
        }
    }
}

/// THE FAULT, by what near10-long did in step 24,885: a rock that was mined long ago and lies in no sector ended once more, on one PC
/// alone, and its pieces took shared numbers, for a sector that is none has no owner.
#[test]
fn nothing_falls_out_of_what_lies_nowhere() {
    for has_owner in [false, true] {
        assert_eq!([false, true].map(|is_own| how(true, false, has_owner, is_own)), [How::Nowhere; 2]);
    }
}

/// While its pieces are made X4 is at an event of the thing, and behind that at what it was at before.
#[test]
fn x4_is_at_the_thing_while_it_falls_apart() {
    let before = local::event(7);
    assert_eq!(local::of_thing(9, || (local::source(), local::of_thing(11, local::source))), (9, 11));
    assert_eq!(local::source(), 7);
    local::event(before);
}

/// Inside a script every PC runs too, but not in a script that hears of it while the thing falls apart: that has its own way.
#[test]
fn a_script_that_breaks_the_thing_does_not_give_the_numbers() {
    assert_eq!((local::at_thing(), local::of_thing(9, local::at_thing), local::at_thing()), (0, 1, 0));
    assert_eq!(local::of_thing(9, || (local::of_thing(11, local::at_thing), local::at_thing())), (1, 1));
    assert!(local::no_script_since(1, 0), "no script at all");
    assert!(local::no_script_since(2, 1), "the script that breaks it is the only one");
    assert!(!local::no_script_since(2, 2), "another one has begun since");
    assert!(!local::no_script_since(0, 1), "a script runs, and X4 is at no thing");
}

/// The log's marks: one digit each, in their order, and none runs into the next.
#[test]
fn a_digit_for_each_mark() {
    assert_eq!(digits([1, 0, 1, 2, 1, 2, 0]), 0x101_2120);
    assert_eq!(digits([0x14, 1]), 0xf1);
}

/// A ship on a super highway is in no sector, but in the world: what falls out of it is there for everybody. A rock that was taken
/// out is in nothing, or in a zone that is in nothing.
#[test]
fn a_highway_is_a_place_and_nothing_is_none() {
    const THING: i32 = -1;
    // Each number stands for an object of that class.
    let at = |class: &i32| Address::new((class + 2) as usize);
    let lies = |way: &[i32]| lies(way.iter().map(at), |own, class| own == at(&class));
    assert!(lies(&[THING, zone::CLASS_ID, sector::CLASS_ID, CLUSTER]), "in a sector");
    assert!(lies(&[THING, zone::CLASS_ID, CLUSTER]), "on a super highway");
    assert!(!lies(&[THING]) && !lies(&[THING, zone::CLASS_ID]) && !lies(&[]));
}
