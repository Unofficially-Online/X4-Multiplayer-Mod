//! Tests of the words of what a ship gives way to.
use super::gives_way::{NO_KEY, OWN_LIST, THINGS, carried, nearer, word};
use crate::session::join::join_world::avoidance_refresh::CONTACT;

/// An entry at this place, with this speed along x.
fn entry(place: [f32; 3], speed: f32) -> [u8; CONTACT] {
    let mut own = [0; CONTACT];
    for (at, number) in [0x10, 0x14, 0x18, 0x50].into_iter().zip([place[0], place[1], place[2], speed]) {
        own[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }
    own
}

/// Who, how far, where and how it moves each have their own bits.
#[test]
fn a_word_says_in_what_two_things_differ() {
    let one = word(0x8de3f, &entry([30.0, 0.0, 40.0], 5.0));
    assert_eq!([one & 0xff_ffff, one >> 24 & 0xf_ffff], [0x8de3f, 500]);
    let differs = |other: u64| {
        [0..24, 24..44, 44..53, 53..62, 62..64].map(|bits| {
            let mask = ((1u64 << bits.len()) - 1) << bits.start;
            (one ^ other) & mask != 0
        })
    };
    assert_eq!(differs(word(0x8de3f, &entry([30.0, -0.0, 40.0], 5.0))), [false; 5], "the sign of a zero");
    assert_eq!(differs(word(0x8de52, &entry([30.0, 0.0, 40.0], 5.0))), [true, false, false, false, false]);
    assert_eq!(differs(word(0x8de3f, &entry([40.0, 0.0, 30.0], 5.0))), [false, false, true, false, false]);
    assert_eq!(differs(word(0x8de3f, &entry([30.0, 0.0, 40.0], 6.0))), [false, false, false, true, false]);
    for flag in [OWN_LIST, NO_KEY] {
        assert_eq!(
            differs(word(0x8de3f | flag, &entry([30.0, 0.0, 40.0], 5.0))),
            [false, false, false, false, true]
        );
    }
    let far = word(1, &entry([1e9, 0.0, 0.0], 0.0));
    assert_eq!([far & 0xff_ffff, far >> 24 & 0xf_ffff], [1, 0xf_ffff], "as far as it goes");
}

/// A ship that stays has its own time whatever place it gets, and one that comes, or comes back, has none.
#[test]
fn a_ship_keeps_its_time_when_others_come_and_go() {
    let (before, looked) = ([3, 7, 9, 0], [30, 70, 90, u64::MAX]);
    assert_eq!(carried(&before, &looked, &[1, 3, 9, 12]), [u64::MAX, 30, 90, u64::MAX]);
    assert_eq!(carried(&before, &looked, &[9, 0, 0, 0]), [90, u64::MAX, u64::MAX, u64::MAX]);
}

/// The nearest things stay, the nearest first, whatever the order X4 has them in.
#[test]
fn the_nearest_stay() {
    let at = |own: u64| word(own, &entry([own as f32, 0.0, 0.0], 0.0));
    let mut things = [0; THINGS];
    [7, 3, 9].into_iter().for_each(|own| nearer(&mut things, at(own)));
    assert_eq!(things[..4], [at(3), at(7), at(9), 0]);
    (20..60).rev().for_each(|own| nearer(&mut things, at(own)));
    assert_eq!([things[3], things[THINGS - 1]], [at(20), at(20 + THINGS as u64 - 4)]);
    nearer(&mut things, at(90));
    assert_eq!(things[THINGS - 1], at(20 + THINGS as u64 - 4));
}
