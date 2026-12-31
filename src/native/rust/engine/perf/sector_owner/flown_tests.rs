//! Tests of how a ship a player flies goes into a record and comes out of it, and of who may put it back.
extern crate std;
use std::vec::Vec;

use super::flown::{
    angles_of, flight_in, gain, is_fresh, is_same, lasting, numbers_of, read_after, rider_in, turn_in,
    turn_of,
};
use super::passing;
use super::passing_tests::Nobody;
use super::records::{DOORS, FLOWN, NUMBERS, Queue, Record};
use super::told::Flight;

/// The rows of a turn by `angle` about the axis `axis`, which has the length 1.
fn turned([x, y, z]: [f32; 3], angle: f32) -> [[f32; 3]; 3] {
    let (sine, cosine) = (x4::math::sinf(angle), x4::math::cosf(angle));
    let rest = 1.0 - cosine;
    [
        [cosine + x * x * rest, x * y * rest - z * sine, x * z * rest + y * sine],
        [y * x * rest + z * sine, cosine + y * y * rest, y * z * rest - x * sine],
        [z * x * rest - y * sine, z * y * rest + x * sine, cosine + z * z * rest],
    ]
}

/// The rows are the same to a hundredth of a millimetre a metre away.
fn are_alike(own: [[f32; 3]; 3], other: [[f32; 3]; 3]) -> bool {
    own.iter().flatten().zip(other.iter().flatten()).all(|(own, other)| (own - other).abs() < 1e-5)
}

/// X4's three angles: to the right, up, and over to a side, each alone and with the others.
#[test]
fn a_turn_has_the_angles_x4_gives_it() {
    let own = |yaw: f32, pitch: f32, roll: f32| {
        let [(a, b), (c, d), (e, f)] = [yaw, pitch, roll].map(|at| (x4::math::sinf(at), x4::math::cosf(at)));
        // The rows of a ship that rolls, then pitches, then yaws.
        let ahead = [a * d, c, b * d];
        let (side, over) = ([b, 0.0, -a], [-a * c, d, -b * c]);
        let right: [f32; 3] = core::array::from_fn(|at| side[at] * f - over[at] * e);
        let up: [f32; 3] = core::array::from_fn(|at| side[at] * e + over[at] * f);
        angles_of([right, up, ahead])
    };
    let all = [[0.0; 3], [2.5, 0.0, 0.0], [0.0, 1.25, 0.0], [0.0, 0.0, -3.0], [-1.0, -0.5, 0.75]];
    for [yaw, pitch, roll] in all {
        let out = own(yaw, pitch, roll);
        let is_near = [yaw, pitch, roll].iter().zip(out).all(|(own, other)| (own - other).abs() < 1e-5);
        assert!(is_near, "{yaw} {pitch} {roll}: {out:?}");
    }
}

/// A ship that hangs on 9 and is turned so.
fn flight(rows: [[f32; 3]; 3]) -> Flight {
    let mut own = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 9, duty: 4, dock: 0 };
    own.pose[..3].copy_from_slice(&[-12_345.678, 0.25, 98_765.4]);
    for (at, row) in [4, 8, 12].into_iter().zip(rows) {
        own.pose[at..at + 3].copy_from_slice(&row);
    }
    own.speed = [310.5, -4.25, 0.0, 0.0, 0.5, -1.25, 0.001, 0.0];
    own
}

/// Whatever way a ship is turned, half a turn about any axis too, its rows come out as they went in; and what came out goes
/// in again as the same number.
#[test]
fn a_turn_comes_out_as_it_went_in() {
    let third = 1.0 / x4::math::sqrtf(3.0);
    let axes = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [third, third, third],
        [third, -third, third],
        [0.6, 0.0, -0.8],
    ];
    for axis in axes {
        for step in -32..=32 {
            let rows = turned(axis, step as f32 * core::f32::consts::PI / 32.0);
            let out = turn_of(turn_in(rows));
            assert!(are_alike(rows, out), "{axis:?} {step}: {rows:?} {out:?}");
            assert!(are_alike(out, turn_of(turn_in(out))));
        }
    }
}

/// A place and a speed come out to the last bit, how it turns nearly, and nothing is said of what its reader has to say.
#[test]
fn a_flight_comes_out_as_it_went_in() {
    let own = flight(turned([0.0, 1.0, 0.0], 0.7));
    let numbers = numbers_of([1, 2, 3], &own, 77).expect("a flight");
    assert_eq!(numbers[..3], [1, 2, 3]);
    let out = flight_in(&numbers);
    assert_eq!(
        (out.pose[..3].to_vec(), out.speed[..4].to_vec()),
        (own.pose[..3].to_vec(), own.speed[..4].to_vec())
    );
    assert!(own.pose.iter().zip(&out.pose).all(|(own, out)| (own - out).abs() < 1e-5));
    assert!(own.speed[4..].iter().zip(&out.speed[4..]).all(|(own, out)| (own - out).abs() < 1e-4));
    assert_eq!((out.parent, out.duty), (0, 0));
    let still = flight_in(&numbers_of([1, 2, 3], &Flight { speed: [0.0; 8], ..own }, 77).expect("a flight"));
    assert_eq!(still.speed, [0.0; 8]);
}

/// What is no number is not told.
#[test]
fn no_number_is_no_flight() {
    let own = flight(turned([1.0, 0.0, 0.0], 0.0));
    for bad in [f32::NAN, f32::INFINITY] {
        let mut pose = own.pose;
        pose[1] = bad;
        assert!(numbers_of([1, 2, 3], &Flight { pose, ..own }, 77).is_none());
        let mut speed = own.speed;
        speed[5] = bad;
        assert!(numbers_of([1, 2, 3], &Flight { speed, ..own }, 77).is_none());
    }
}

/// A record says after which step it was read, whichever of the last 512 it was, and a ship that flies as before is the same.
#[test]
fn a_flight_says_when_it_was_read() {
    let own = flight(turned([0.0, 1.0, 0.0], 0.7));
    let at = |tick| numbers_of([1, 2, 3], &own, tick).expect("a flight");
    for tick in [0, 1, 511, 512, 70_001] {
        for late in [0, 1, 9, 511] {
            assert_eq!(read_after(&at(tick), tick + late), tick, "{tick} {late}");
        }
        assert_eq!(flight_in(&at(tick)).speed, flight_in(&at(0)).speed);
    }
    assert!(is_same(&at(3), &at(500)));
    let other = Flight { speed: [310.5, -4.25, 0.0, 0.0, 0.5, -1.25, 0.002, 0.0], ..own };
    assert!(!is_same(&at(3), &numbers_of([1, 2, 3], &other, 3).expect("a flight")));
}

/// How a ship brakes or speeds up is read from two records of it, however it is turned; never from two of different ships or
/// places or with a gap between them, and a jolt is none.
#[test]
fn a_ship_that_brakes_is_seen_to() {
    let fast = |speed: f32, tick: u64, keys: [u64; 3]| {
        let mut own = flight(turned([0.0, 1.0, 0.0], 0.7));
        own.speed[..3].copy_from_slice(&[speed * 0.6, 0.0, speed * -0.8]);
        (numbers_of(keys, &own, tick).expect("a flight"), tick)
    };
    let ship = [1, 2, 3];
    let is_near = |own: f32, other: f32| (own - other).abs() < 0.01;
    assert!(is_near(gain(&fast(4_800.0, 20, ship), &fast(4_730.0, 22, ship)), -35.0));
    assert!(is_near(gain(&fast(0.0, 20, ship), &fast(12.0, 24, ship)), 3.0));
    assert_eq!(gain(&fast(100.0, 20, ship), &fast(100.0, 22, ship)), 0.0);
    for other in [[9, 2, 3], [1, 9, 3], [1, 2, 9]] {
        assert_eq!(gain(&fast(100.0, 20, other), &fast(50.0, 22, ship)), 0.0, "{other:?}");
    }
    for tick in [20, 19, 60] {
        assert_eq!(gain(&fast(100.0, 20, ship), &fast(50.0, tick, ship)), 0.0, "{tick}");
    }
    assert_eq!(gain(&([0; NUMBERS], 0), &fast(50.0, 2, ship)), 0.0);
    assert_eq!([[-35.0, -30.0], [-30.0, -35.0], [2.0, 900.0]].map(lasting), [-30.0, -30.0, 2.0]);
    assert_eq!([[-35.0, 0.0], [0.0, -35.0], [-35.0, 2.0], [900.0, -2.0]].map(lasting), [0.0; 4]);
}

/// A turn puts a ship back that was told so long ago, that is in another sector now, or that nobody told so.
#[test]
fn a_turn_puts_back_what_is_old() {
    let newest = [[0; 3], [7, 100, 1_000], [8, 200, 900]];
    let fresh = |key, sector, tick| is_fresh(newest.into_iter(), key, sector, tick);
    assert!(fresh(7, 100, 1_000) && fresh(7, 100, 1_063) && fresh(8, 200, 963));
    assert!(!fresh(7, 100, 1_064) && !fresh(8, 200, 1_000));
    assert!(!fresh(7, 200, 1_001) && !fresh(9, 100, 1_001) && !fresh(0, 0, 1));
}

/// The frame of a highway lies where the first player is who was told to ride there lately; X4 has no place before its beginning
/// or behind its end.
#[test]
fn a_highways_frame_lies_at_its_first_rider() {
    let at = |road: u64, along: f32, read: u64| {
        let mut own = flight(turned([0.0, 1.0, 0.0], 0.0));
        own.pose[2] = along;
        (numbers_of([1, road, 3], &own, read).expect("a flight"), read)
    };
    let told = [([0; NUMBERS], 0), at(7, 0.25, 900), at(8, 0.5, 990), at(8, 0.75, 995), at(9, 1.5, 995)];
    let rider = |road, tick| rider_in(told.into_iter(), road, tick);
    assert_eq!(rider(8, 1_000), Some(0.5));
    assert_eq!(rider(9, 1_000), Some(1.0));
    // Nobody rides there any more, or ever did.
    assert_eq!([rider(7, 1_000), rider(5, 1_000), rider(0, 10)], [None; 3]);
}

/// One part does such records, no other record may go by one or be gone by, and one that is told keeps nothing in the line.
#[test]
fn a_flight_stands_in_no_line() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&FLOWN)).count(), 1);
    assert_eq!(passing::names_at(FLOWN), None);
    let line = std::boxed::Box::new(Queue::new());
    let other = Record { kind: 97, numbers: [5; NUMBERS] };
    assert!(line.add(other, 1));
    let mut out = [0u8; 240];
    let mut sent = Vec::new();
    assert!(line.message(&mut out, &Nobody, |_| true, |record, _| sent.push(*record)) > 0);
    line.done(&Record { kind: FLOWN, numbers: [1; NUMBERS] });
    assert!(sent == [other] && !line.are_done_to(1));
    line.done(&other);
    assert!(line.are_done_to(1));
}
