//! Tests of the order a pilot hears of whom its radar found in.
use super::heard_order::{Lined, line};
use super::in_order::Contact;

/// Room for a short list.
const ROOM: [Contact; 8] = [Contact { key: 0, at: 0, thing: 0 }; 8];

/// The game of row 495: two ships with the same runtime IDs on both PCs and a drone with one of each PC's own.
/// The IDs are written in tens: the address table reads what looks like a place in X4.
#[test]
fn the_drone_stands_in_one_place_on_both_pcs() {
    let heard = |drone: u64, mut ids: [u64; 3]| {
        let key_of = |runtime: u64| match runtime {
            35_480_059 => Some(0x8002),
            35_487_928 => Some(0x8001),
            own if own == drone => Some(0x8009),
            _ => None,
        };
        let lined = line(&mut ids, &mut ROOM.clone(), key_of, |_| false).unwrap();
        (ids.map(|own| key_of(own).unwrap()), lined)
    };
    let (one, was_one) = heard(65_187_921, [35_480_059, 35_487_928, 65_187_921]);
    let (two, was_two) = heard(31_926_252, [31_926_252, 35_480_059, 35_487_928]);
    assert_eq!(one, [0x8009, 0x8002, 0x8001]);
    assert_eq!(one, two);
    assert_eq!(was_one.is, was_two.is);
    assert_ne!(was_one.was, was_two.was);
    assert!(was_one.is != was_one.was && was_two.is == was_two.was);
}

/// What has no key stands behind the others as X4 had it, and nothing is lost.
#[test]
fn who_has_no_key_is_heard_of_last() {
    let mut ids = [5, 70, 6, 90, 7];
    let key_of = |own: u64| (own >= 10).then_some(own);
    let lined = line(&mut ids, &mut ROOM.clone(), key_of, |_| false).unwrap();
    assert_eq!(ids, [90, 70, 5, 6, 7]);
    assert_eq!((lined.nameless, lined.others), (3, 5));
}

/// Row 463: the signs beside a highway are there on one PC alone. They stand behind all, and the numbers are those of the PC without.
#[test]
fn a_sign_is_in_no_number() {
    let key_of = |own: u64| (own >= 10).then_some(own);
    let with = |ids: &mut [u64]| line(ids, &mut ROOM.clone(), key_of, |own| own < 3).unwrap();
    let (mut one, mut two) = ([1, 70, 2, 90, 7], [70, 90, 7]);
    assert_eq!(with(&mut one), with(&mut two));
    assert_eq!((&one[..3], two), (&[90, 70, 7][..], [90, 70, 7]));
}

/// A list that finds no room is left as it is.
#[test]
fn a_list_without_room_stays() {
    let mut ids = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    assert_eq!(line(&mut ids, &mut ROOM.clone(), Some, |_| false), None::<Lined>);
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
}
