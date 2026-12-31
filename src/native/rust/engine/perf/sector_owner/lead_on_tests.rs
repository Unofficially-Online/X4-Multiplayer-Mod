//! When a way to a ship is good no more. X4's look itself is X4's code; here it is a stand-in that says what it was shown.
use x4::Address;
use x4::data::{flight_point, nav_point};

use super::lead_on::{Looked, Way, becomes, looked};

/// Where in a point, and in the one it keeps, its place stands, in words of 32 bits.
const X: usize = flight_point::proposed::DATA as usize / 4;

/// A point of a way in X4's shape, and the place it keeps for where its target was.
#[repr(C, align(16))]
struct Point([u32; flight_point::proposed::SIZE as usize / 4]);
#[repr(C, align(16))]
struct Kept([u32; nav_point::proposed::SIZE as usize / 4]);

fn at<T>(own: &mut T) -> Address {
    Address::new(core::ptr::from_mut(own).expose_provenance())
}

const NO_POINT: Point = Point([0; flight_point::proposed::SIZE as usize / 4]);
const NO_PLACE: Kept = Kept([0; nav_point::proposed::SIZE as usize / 4]);

/// `point` is one at 12 m on its target now, laid when that one was at 40 km, which `kept` says.
fn laid(point: &mut Point, kept: &mut Kept) -> Address {
    kept.0[X] = 40_000.0_f32.to_bits();
    point.0[X] = 12.0_f32.to_bits();
    let own = at(point);
    own.offset(flight_point::SUB_POINT).store_plain(at(kept));
    own
}

/// What X4's look is shown: whether the point keeps a place, that one's x, and the point's own.
fn shown(point: Address) -> (bool, f32, f32) {
    let kept = point.offset(flight_point::SUB_POINT).load_plain::<Address>();
    let x = |own: Address| own.offset(4 * X).load_plain::<f32>();
    (!kept.is_null(), if kept.is_null() { 0.0 } else { x(kept) }, x(point))
}

/// The sector alone says it, whether it has an owner or not. What X4 did not keep is X4's to answer.
#[test]
fn a_way_ends_when_the_ship_is_in_another_sector() {
    let [one, other, road] = [0x1000, 0x2000, 0].map(Address::new);
    assert_eq!(becomes(Some(one), one), Way::Stays);
    assert_eq!([becomes(Some(one), other), becomes(Some(other), one)], [Way::Ends, Way::Ends]);
    // Onto a super highway and off it a way ends. On it the places are the same everywhere.
    assert_eq!([becomes(Some(one), road), becomes(Some(road), one)], [Way::Ends, Way::Ends]);
    assert_eq!([becomes(Some(road), road), becomes(None, one), becomes(None, road)], [Way::X4s; 3]);
}

/// The red: over 50 km from where the way was laid to on one PC alone. X4 is not shown that place, and has it back behind its look.
#[test]
fn a_way_that_stays_shows_x4_no_place() {
    let (mut point, mut kept) = (NO_POINT, NO_PLACE);
    let own = laid(&mut point, &mut kept);
    let place = own.offset(flight_point::SUB_POINT).load_plain::<Address>();
    let mut saw = None;
    let look = || -> Looked {
        saw = Some(shown(own));
        (7, true)
    };
    assert_eq!(looked(own, Way::Stays, look), (7, true));
    assert_eq!(saw, Some((false, 0.0, 12.0)));
    assert_eq!(own.offset(flight_point::SUB_POINT).load_plain::<Address>(), place);
    assert_eq!(shown(own), (true, 40_000.0, 12.0));
}

/// Both of X4's questions are answered with too far. A way that is still there behind that has its places again.
#[test]
fn a_way_that_ends_is_too_far_for_x4() {
    let (mut point, mut kept) = (NO_POINT, NO_PLACE);
    let own = laid(&mut point, &mut kept);
    let mut saw = None;
    let look = || -> Looked {
        saw = Some(shown(own));
        (1, true)
    };
    assert_eq!(looked(own, Way::Ends, look), (1, true));
    let (is_kept, was, now) = saw.unwrap();
    assert!(is_kept && [was, now].iter().all(|x| x * x > 2.5e9 * 100.0));
    assert_eq!(shown(own), (true, 40_000.0, 12.0));
}

/// X4 turns the point with the ship and measures from the place in its sector: over 50 km, however the ship is turned. The red is the
/// first, a ship that is not turned at all: with both places out equally far there was nothing between them.
#[test]
fn a_way_that_ends_is_too_far_whichever_way_the_ship_is_turned() {
    for (cos, sin) in [(1.0_f32, 0.0_f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.6, 0.8), (-0.8, 0.6)] {
        let (mut point, mut kept) = (NO_POINT, NO_PLACE);
        let own = laid(&mut point, &mut kept);
        let mut away = 0.0;
        let look = || -> Looked {
            let (_, was, now) = shown(own);
            let [x, z] = [now * cos - was, now * sin];
            away = x * x + z * z;
            (1, true)
        };
        assert_eq!(looked(own, Way::Ends, look), (1, true));
        assert!(away.is_finite() && away > 2.5e9 * 100.0, "turned by {cos} {sin}: {away}");
    }
}

/// X4 has thrown the points away: nothing is written where they were.
#[test]
fn nothing_is_written_to_a_way_that_is_gone() {
    for way in [Way::Stays, Way::Ends] {
        let (mut point, mut kept) = (NO_POINT, NO_PLACE);
        let own = laid(&mut point, &mut kept);
        let look = || -> Looked {
            own.offset(4 * X).store_plain(5.0_f32);
            own.offset(flight_point::SUB_POINT).store_plain(Address::NULL);
            (0, false)
        };
        assert_eq!(looked(own, way, look), (0, false));
        assert_eq!(shown(own), (false, 0.0, 5.0));
    }
}

/// X4's own look sees the points as they are.
#[test]
fn x4s_own_look_is_left_alone() {
    let (mut point, mut kept) = (NO_POINT, NO_PLACE);
    let own = laid(&mut point, &mut kept);
    assert_eq!(looked(own, Way::X4s, || (3, shown(own) == (true, 40_000.0, 12.0))), (3, true));
}
