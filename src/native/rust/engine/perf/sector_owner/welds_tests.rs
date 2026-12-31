use x4::math::fabsf;

use super::welds::{pack, unpack};

/// `a` and `b` are the same to `off`.
fn near(a: f32, b: f32, off: f32) -> bool {
    fabsf(a - b) <= off
}

#[test]
fn a_place_goes_into_one_number_and_comes_back() {
    for place in [[0.0, 0.0], [12.345, -7.891], [-1040.0, 1040.0], [-0.001, 0.001]] {
        for front in [[0.0, 1.0], [0.0, -1.0], [1.0, 0.0], [-1.0, 0.0], [0.6, 0.8], [-0.6, -0.8], [0.8, -0.6]]
        {
            let (there, way) = unpack(pack(place, front)).expect("there is a place");
            for at in 0..2 {
                assert!(near(there[at], place[at], 0.0006), "{place:?} {there:?}");
                assert!(near(way[at], front[at], 0.00001), "{front:?} {way:?}");
            }
        }
    }
}

#[test]
fn nothing_is_no_place() {
    assert_eq!(unpack(0), None);
    // Neither what is too far nor what is no number is taken for it.
    for own in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0e9, 1.0e9] {
        assert!(unpack(pack([own; 2], [own; 2])).is_some());
        assert_ne!(pack([own; 2], [0.0, 1.0]), 0);
    }
}

#[test]
fn the_same_number_gives_the_same_place() {
    let own = pack([3.25, -2.5], [0.28, 0.96]);
    assert_eq!(unpack(own), unpack(own));
    let ([across, along], front) = unpack(own).expect("there is a place");
    assert_eq!(pack([across, along], front), own);
}
