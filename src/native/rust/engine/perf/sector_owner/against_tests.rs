//! Tests of a ship that is flown against another thing: what is told of it is what the zone sees.
extern crate std;
use std::vec::Vec;

use super::against::{Four, Seen, Way};

/// A thing that is turned a quarter to the right, away from the middle, and moves and spins: its right is the zone's
/// behind, its ahead the zone's right.
const RING: Way = Way {
    at: [100.0, 20.0, -300.0, 0.0],
    axes: [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
    speed: [5.0, 0.0, 0.0, 0.0],
    spin: [0.0, 2.0, 0.0, 0.0],
};
/// Turned as what it is seen from.
const STRAIGHT: [Four; 3] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

/// A ship at `at`, turned as what it is seen from, with this speed and this spin, now and a step ago.
fn seen(at: Four, speed: Four, spin: Four) -> Seen {
    let [right, up, ahead] = STRAIGHT;
    let pose = [at, right, up, ahead];
    Seen { pose, motion: [speed, spin], before: (pose, [speed, spin]) }
}

/// 10 m before the ring, along its axes: in the zone it is to the right of it and looks to the right, and goes along with the
/// ring, which turns it round itself as well.
#[test]
fn a_ship_seen_from_a_ring_is_seen_from_the_zone() {
    let own = seen([0.0, 0.0, 10.0, 7.0], [0.0, 0.0, 50.0, 7.0], [0.0, 0.0, 1.0, 7.0]).turned(&RING);
    let [at, axes @ ..] = own.pose;
    assert_eq!(at, [110.0, 20.0, -300.0, 0.0]);
    assert_eq!(axes, RING.axes, "it is turned as the ring is");
    // 50 ahead, 5 with the ring, and 2 round it at an arm of 10 to the right: 20 to behind.
    assert_eq!(own.motion, [[55.0, 0.0, -20.0, 0.0], [1.0, 2.0, 0.0, 0.0]]);
    assert_eq!(own.before, (own.pose, own.motion));
}

/// Seen from a thing in the middle of the zone that stands there straight nothing is otherwise, to the last bit.
#[test]
fn seen_from_the_middle_all_stays() {
    let middle = Way { axes: STRAIGHT, ..Way::default() };
    let own = seen([1.1, -2.2, 3.3, 0.0], [4.4, 5.5, -6.6, 0.0], [0.7, 0.8, 0.9, 0.0]);
    assert_eq!(own.turned(&middle), own);
}

/// What was a step ago goes over by itself, but for the arm of its speed, which is that of now.
#[test]
fn what_was_a_step_ago_goes_over_too() {
    let now = seen([0.0, 0.0, 10.0, 0.0], [0.0; 4], [0.0; 4]);
    let was = seen([0.0, 0.0, 4.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0; 4]);
    let (pose, motion) = Seen { before: was.before, ..now }.turned(&RING).before;
    assert_eq!(pose, was.turned(&RING).pose);
    assert_eq!(motion, [[5.0, 1.0, -20.0, 0.0], RING.spin]);
}

/// Each number is in the word of the controller X4 has it in, and no other word is one of them. That each of these is told is in
/// the list of C (`pjoin_pctl_offsets`), which no unit test can ask.
#[test]
fn every_number_is_in_its_word() {
    let row = |row: u8| core::array::from_fn(|i| f32::from(row * 4 + i as u8 + 1));
    let own = Seen {
        pose: [row(0), row(1), row(2), row(3)],
        motion: [row(4), row(5)],
        before: ([row(8), row(9), row(10), row(11)], [row(6), row(7)]),
    };
    let all = (0..0x720).step_by(8).filter_map(|at| own.word(at).map(|word| (at, word)));
    let (places, words): (Vec<_>, Vec<_>) = all.unzip();
    let expected: Vec<_> = (0..24u8)
        .map(|word| [1, 2].map(|i| u64::from(f32::from(word * 2 + i).to_bits())))
        .map(|[low, high]| low | high << 32)
        .collect();
    assert_eq!(words, expected);
    let told = [0x100..0x140, 0x160..0x180, 0x220..0x280];
    assert_eq!(places, told.into_iter().flat_map(|own| own.step_by(8)).collect::<Vec<usize>>());
}
