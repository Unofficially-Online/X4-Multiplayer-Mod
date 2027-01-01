//! Tests of the order a ship's steering gets what it gives way to in.
use super::gives_order::{MOST, line};

/// Things from 1,000 on have a number of each PC's own, and their key is their last three digits; 1,000 itself has none.
fn key_of(thing: usize) -> Option<u64> {
    (thing >= 1_000).then_some(thing as u64 % 1_000)
}

/// Two drones stand behind the ships on one PC and among them on the other: both steer by one list.
#[test]
fn both_pcs_add_up_in_one_order() {
    let mut behind = [11, 12, 13, 14, 1_005, 1_009];
    let mut among = [11, 2_009, 12, 2_005, 13, 14];
    let one = line(&mut behind, key_of).unwrap().unwrap();
    let two = line(&mut among, key_of).unwrap().unwrap();
    assert_eq!(behind, [11, 12, 13, 14, 1_009, 1_005]);
    assert_eq!(among, [11, 12, 13, 14, 2_009, 2_005]);
    assert_eq!(one.is, two.is);
    assert_ne!(one.was, two.was);
    assert!(one.is_moved && two.is_moved);
}

/// A list without such a thing is not touched, and one that stands right is not moved.
#[test]
fn what_stands_right_stays() {
    let mut ships = [14, 12, 13];
    assert_eq!(line(&mut ships, key_of), Ok(None));
    assert_eq!(ships, [14, 12, 13]);
    let mut right = [14, 12, 1_009, 1_005];
    assert!(!line(&mut right, key_of).unwrap().unwrap().is_moved);
    assert_eq!(right, [14, 12, 1_009, 1_005]);
}

/// What only this PC has comes last, as it stood, and nothing is lost.
#[test]
fn who_has_no_key_comes_last() {
    let mut all = [1_000, 11, 3_000, 1_007, 12];
    let with = line(&mut all, key_of).unwrap().unwrap();
    assert_eq!(all, [11, 12, 1_007, 1_000, 3_000]);
    // and is no part of the number all PCs are to have alike
    assert_eq!(with.is, line(&mut [11, 1_007, 12, 13], key_of).unwrap().unwrap().is);
}

/// More of them than there is room for: the list stays as X4 made it.
#[test]
fn a_list_with_too_many_stays() {
    let mut all = [0; MOST + 2];
    all.iter_mut().enumerate().for_each(|(at, own)| *own = 2_001 + at);
    let before = all;
    assert_eq!(line(&mut all, key_of), Err(()));
    assert_eq!(all, before);
}
