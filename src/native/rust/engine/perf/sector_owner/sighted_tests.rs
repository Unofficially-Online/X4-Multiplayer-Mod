//! Tests of the names of whom radars see.
extern crate std;
use std::{boxed::Box, vec::Vec};

use super::asks::part_name;
use super::sighted::Tally;

/// Each thing with its number, after these sights: who looks, and whom he sees.
fn seen(sights: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let tally = Box::new(Tally::<8, 32>::new());
    tally.add(0x99, 0x98);
    tally.clear(); // what another sector left
    sights.iter().for_each(|&(looker, other)| tally.add(other, looker));
    let mut all = Vec::new();
    tally.each(|key, number| all.push((key, number)));
    all
}

/// The order of the sights does not count, and one more on one PC changes the number of that thing alone.
#[test]
fn the_unlike_thing_has_a_name() {
    let one = seen(&[(0x11, 0x5), (0x12, 0x5), (0x11, 0x3)]);
    assert_eq!(one, seen(&[(0x11, 0x3), (0x12, 0x5), (0x11, 0x5)]));
    assert_eq!(one.iter().map(|own| own.0).collect::<Vec<_>>(), [0x3, 0x5]);
    let more = seen(&[(0x11, 0x5), (0x12, 0x5), (0x11, 0x3), (0x13, 0x3)]);
    assert_eq!((more.len(), more[1]), (2, one[1]));
    assert_ne!(more[0], one[0]);
}

/// A thing without a key is one as well, and more than have a place are left out.
#[test]
fn what_has_no_name_or_no_place() {
    assert_eq!(seen(&[(0x11, 0)]).len(), 1);
    let many: Vec<_> = (1..=20).map(|key| (0x11, key)).collect();
    assert_eq!(seen(&many).iter().map(|own| own.0).collect::<Vec<_>>(), (1..=8).collect::<Vec<_>>());
}

/// A line's name: what it is, the sector, and which of its lines.
#[test]
fn a_part_has_its_own_name() {
    let name = part_name(b'S', 0x9e4, 0xb);
    assert_eq!(name.split(|&letter| letter == 0).next(), Some(&b"S9e4.b"[..]));
}
