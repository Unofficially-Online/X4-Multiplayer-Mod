//! Tests of the super highways' own scenes.
use x4::Address;

use super::rides::{Lies, RIDES, firsts, goes_along, is_idle};

/// Two who fly on one highway share its scene, and the first in the order of the slots counts, whoever else this PC sees.
#[test]
fn a_highway_is_the_first_riders() {
    let flown = |highway: usize, point: usize| (Address::new(highway), Address::new(point));
    let all = firsts([flown(0x100, 0x1), flown(0x200, 0x2), flown(0x100, 0x3)].into_iter());
    let found = all.map(|own| own.map(|(highway, point)| (highway.value(), point.value())));
    assert_eq!(found[..3], [Some((0x100, 0x1)), Some((0x200, 0x2)), None]);
    assert_eq!(firsts(core::iter::empty()).iter().flatten().count(), 0);
}

/// Eight players on eight highways have eight.
#[test]
fn there_is_one_for_each_player() {
    let all = firsts((1..=8).map(|at| (Address::new(at * 0x100), Address::new(at))));
    assert_eq!(all.iter().flatten().count(), 8);
}

/// The frame of a highway that is everybody's goes along with the same player on every PC, whoever sits there: on a super highway
/// once it has its scene, not from the step on in which that player's own PC has the ship there; in a sector nobody owns where
/// the view counts everywhere. Only in a sector with an owner each PC lays its own player's too.
#[test]
fn a_frame_goes_along_with_the_same_player_everywhere() {
    for lies in [Lies::Apart(false), Lies::Apart(true), Lies::In(0)] {
        for counts in [false, true] {
            assert_eq!(goes_along(lies, true, counts), goes_along(lies, false, counts), "{lies:?} {counts}");
        }
    }
    assert!(!goes_along(Lies::Apart(false), true, true) && goes_along(Lies::Apart(true), false, false));
    assert!(goes_along(Lies::In(0), false, true) && !goes_along(Lies::In(0), true, false));
    assert!(goes_along(Lies::In(2), true, false) && !goes_along(Lies::In(2), false, false));
}

/// One of these is stepped only while a highway has it; what is none of them, whatever is in it.
#[test]
fn only_a_ridden_one_is_stepped() {
    assert!((0..RIDES).all(is_idle) && !is_idle(RIDES));
}
