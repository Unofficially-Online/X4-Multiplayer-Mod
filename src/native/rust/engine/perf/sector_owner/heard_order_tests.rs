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
        let lined = line(&mut ids, &mut ROOM.clone(), key_of).unwrap();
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
    let lined = line(&mut ids, &mut ROOM.clone(), |own| (own >= 10).then_some(own)).unwrap();
    assert_eq!(ids, [90, 70, 5, 6, 7]);
    assert_eq!(lined.nameless, 3);
}

/// A list that finds no room is left as it is.
#[test]
fn a_list_without_room_stays() {
    let mut ids = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    assert_eq!(line(&mut ids, &mut ROOM.clone(), Some), None::<Lined>);
    assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
}
