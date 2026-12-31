//! Tests of the orders the builders' script of a mod gets of ships in sectors with an owner.
extern crate std;
use std::vec;
use std::vec::Vec;

use super::errands::{Errand, Errands, Kept, NONE, Once, is_of_builders, more, pack, split, unpack};

/// The orders with these numbers; the first is about the station 90.
fn orders(numbers: [u64; 2]) -> Errands {
    let mut all = NONE;
    all[0] = Errand { number: numbers[0], station: 90, name: 0 };
    all[1] = Errand { number: numbers[1], station: 0, name: u32::from(numbers[1] != 0) * 2 };
    all
}

/// What the owner writes is what the others read, and what comes behind it is still there.
#[test]
fn a_record_brings_the_orders() {
    let told = [(7u64, orders([1, 2])), (1 << 40, NONE), (9, orders([u64::MAX, 0]))];
    let mut room = vec![0u8; 400];
    let bytes = pack(&mut room, told.into_iter()).expect("there is room");
    room[bytes..bytes + 4].copy_from_slice(b"more");
    let (own, rest) = split(&room[..bytes + 4]).expect("it is whole");
    assert_eq!(unpack(own).collect::<Vec<_>>(), told);
    assert_eq!(rest, b"more");
    assert!(split(&room[..bytes - 1]).is_none(), "it is cut short");
    assert!(pack(&mut room[..100], told.into_iter()).is_none(), "there is no room");
    let empty = pack(&mut room, core::iter::empty()).expect("there is room for nothing");
    assert_eq!(split(&room[..empty]).map(|(own, rest)| [own.len(), rest.len()]), Some([0, 0]));
}

/// A ship has what was told last, in the sector it was told in alone, and nothing once it has none.
#[test]
fn a_ship_has_what_was_told_last() {
    let kept = Kept::<2>::new();
    let nobody = |_| false;
    assert!(kept.tell(1, 50, orders([11, 12]), nobody) && kept.tell(2, 50, orders([21, 0]), nobody));
    assert_eq!(kept.of(1, 50), orders([11, 12]));
    assert_eq!(kept.of(1, 51), NONE, "that is another sector");
    assert_eq!(kept.named(12).map(|own| own.name), Some(2));
    assert_eq!(kept.named(0), None);
    assert!(kept.tell(1, 51, orders([13, 0]), nobody));
    assert_eq!([kept.of(1, 50), kept.of(1, 51)], [NONE, orders([13, 0])]);
    assert_eq!(kept.named(11), None, "the ship has it no longer");
    assert!(!kept.tell(3, 50, orders([31, 0]), nobody), "there is no room");
    assert!(kept.tell(3, 50, orders([31, 0]), |ship| ship == 2), "one that is gone makes some");
    assert_eq!([kept.of(2, 50), kept.of(3, 50)], [NONE, orders([31, 0])]);
    assert!(kept.tell(3, 50, NONE, nobody));
    assert_eq!(kept.named(31), None);
    kept.retain(|_, sector| sector != 51);
    assert_eq!(kept.of(1, 51), NONE);
}

/// Which ship, which order, and where they stand is in the number two PCs compare.
#[test]
fn each_list_counts() {
    let own = more(0, 7, &orders([1, 2]));
    assert_eq!(own, more(0, 7, &orders([1, 2])));
    for (key, all) in [(8, orders([1, 2])), (7, orders([2, 1])), (7, orders([1, 0])), (7, NONE)] {
        assert_ne!(own, more(0, key, &all));
    }
}

/// Two PCs whose scripts look at the same ships, one of them thrice at one, count the same lists; so they do when they look
/// from one to the other and back. In the next step each counts again, and a list without room counts every time.
#[test]
fn a_list_counts_once_a_step() {
    let counted = |looks: &[(u64, u64)]| {
        let once = Once::<2>::new();
        looks.iter().copied().filter(|&(tick, list)| once.is_first(tick, list)).collect::<Vec<_>>()
    };
    let same = [(5, 70), (5, 80), (6, 70)];
    assert_eq!(counted(&[(5, 70), (5, 80), (6, 70)]), same);
    assert_eq!(counted(&[(5, 70), (5, 70), (5, 70), (5, 80), (5, 70), (5, 80), (6, 70), (6, 70)]), same);
    assert_eq!(counted(&[(5, 1), (5, 2), (5, 3), (5, 3), (5, 1)]), [(5, 1), (5, 2), (5, 3), (5, 3)]);
}

/// The parts of the script begin with its name.
#[test]
fn the_script_is_known_by_its_name() {
    assert!(is_of_builders(b"ATF_Builders.GuardCheck\0\0"));
    assert!(!is_of_builders(b"ATF_Safety.GuardCheck"));
}
