//! Tests of the number that says where ships on autopilot came out, and of the press that is newer than a piece.
use super::comes_out::{newest, sum_of};

/// A ship at the exit of gate24-ef's gate, straight ahead at 280 m/s.
const FLIES: [[f32; 4]; 6] = [
    [-7768.274, 53.493, -20935.215, 1.0],
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 280.0, 0.0],
    [0.0; 4],
];

/// Every number of the place, the axes, the speed and the spin is in it, and so are the step and the player; the fourth of a row,
/// which X4 leaves as it finds it, is not.
#[test]
fn whatever_is_otherwise_changes_the_number() {
    let own = sum_of(7, 6_665, 2, &FLIES);
    assert_eq!(own, sum_of(7, 6_665, 2, &FLIES));
    assert_ne!(own, sum_of(8, 6_665, 2, &FLIES));
    assert_ne!(own, sum_of(7, 6_666, 2, &FLIES));
    assert_ne!(own, sum_of(7, 6_665, 3, &FLIES));
    for row in 0..6 {
        for at in 0..4 {
            let mut other = FLIES;
            other[row][at] += 0.25;
            assert_eq!(own == sum_of(7, 6_665, 2, &other), at == 3, "{row} {at}");
        }
    }
}

/// A press between the writing of a piece and its step stands over the word in it, on and off; an older one does not, and one
/// that says the same is not counted.
#[test]
fn a_press_since_the_writing_wins() {
    for is_on in [false, true] {
        assert_eq!(newest(None, is_on, 100), (is_on, false));
        for (tick, is_newer) in [(99, false), (100, true), (104, true)] {
            assert_eq!(newest(Some((tick, !is_on)), is_on, 100), (is_on != is_newer, is_newer), "{tick}");
            assert_eq!(newest(Some((tick, is_on)), is_on, 100), (is_on, false), "{tick}");
        }
    }
}
