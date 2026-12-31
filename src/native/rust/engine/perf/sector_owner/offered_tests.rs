//! The offers for ships that ask from outside, and X4's list as it is read.
extern crate std;
use std::vec::Vec;

use super::offered::{Offer, Offers, places};

/// What `ship` was offered in step `since`.
const fn offer(ship: u64, wreck: u64, since: u64) -> Offer {
    Offer { ship, sector: 7, wreck, since }
}

/// A ship has its last offer in a sector, and has it once. Those in other sectors stay.
#[test]
fn a_ship_gets_its_last_offer_once() {
    let all = Offers::<4>::new();
    let elsewhere = Offer { sector: 8, ..offer(1, 0x13, 13) };
    assert_eq!(all.take(1, 7), None);
    assert_eq!(all.put(offer(1, 0x11, 10)), None);
    assert_eq!(all.put(offer(2, 0x22, 11)), None);
    assert_eq!(all.put(offer(1, 0x12, 12)), Some(offer(1, 0x11, 10)));
    assert_eq!(all.put(elsewhere), None);
    assert_eq!((all.of(0x11), all.of(0x12), all.of(0x22), all.of(0)), (0, 1, 1, 0));
    assert_eq!(all.take(1, 7), Some(offer(1, 0x12, 12)));
    assert_eq!((all.take(1, 7), all.take(0, 0)), (None, None)); // a ship without a key gets no free place either
    assert_eq!(all.take(1, 8), Some(elsewhere));
    assert_eq!((all.take(2, 8), all.take(2, 7)), (None, Some(offer(2, 0x22, 11))));
}

/// When there is no room the oldest goes, and whoever holds its wreck hears of it.
#[test]
fn the_oldest_goes_when_all_places_are_taken() {
    let all = Offers::<2>::new();
    assert_eq!([(1, 0x11, 10), (2, 0x22, 11)].map(|(a, b, c)| all.put(offer(a, b, c))), [None; 2]);
    assert_eq!(all.put(offer(3, 0x33, 12)), Some(offer(1, 0x11, 10)));
    assert_eq!((all.take(1, 7), all.take(2, 7)), (None, Some(offer(2, 0x22, 11))));
}

/// Each ends once, in its step and not before, or all of them do.
#[test]
fn each_ends_in_its_time() {
    let all = Offers::<4>::new();
    let ended = |tick: u64, are_all: bool| {
        let mut ended = Vec::new();
        all.end(tick, are_all, 100, |own| ended.push(own.ship));
        ended
    };
    [(1, 0x11, 10), (2, 0x22, 20), (3, 0x33, 30)].map(|(a, b, c)| all.put(offer(a, b, c)));
    assert_eq!(ended(109, false), []);
    assert_eq!(ended(110, false), [1]);
    assert_eq!(ended(110, false), []);
    assert_eq!(ended(111, true), [2, 3]);
    assert_eq!(ended(999, true), []);
}

/// When a wreck's sector has another owner, all that are of it are over, and no other.
#[test]
fn what_is_of_one_wreck_ends() {
    let all = Offers::<4>::new();
    [(1, 0x11, 10), (2, 0x22, 20), (3, 0x11, 30)].map(|(a, b, c)| all.put(offer(a, b, c)));
    let mut ended = Vec::new();
    all.end_of(0x11, |own| ended.push(own.ship));
    all.end_of(0, |own| ended.push(own.ship));
    assert_eq!(ended, [1, 3]);
    assert_eq!((all.of(0x11), all.of(0x22)), (0, 1));
}

/// X4's list has its places in itself, until there are too many: then it begins with where they are.
#[test]
fn both_kinds_of_lists_are_read() {
    let list = std::vec![0_usize; 0x402].leak();
    let at = x4::Address::new(list.as_ptr().expose_provenance());
    list[0x400..].copy_from_slice(&[0x400, 3]);
    assert_eq!(places(at), (at, 3));
    (list[0], list[0x400], list[0x401]) = (0x1230, 0x800, 1_025);
    assert_eq!(places(at), (x4::Address::new(0x1230), 1_025));
}
