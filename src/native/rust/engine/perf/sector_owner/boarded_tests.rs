//! X4's list of the boardings that run.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::Decides;
use super::boarded::{MOST, all_numbers, numbers, wants};

/// A vector of these numbers, as X4 lays it out.
fn vector(all: &[u64]) -> Address {
    let held: &'static [u64] = Box::leak(all.to_vec().into_boxed_slice());
    let first = held.as_ptr().expose_provenance();
    let last = first + all.len() * 8;
    Address::new(Box::leak(Box::new([first, last, last])).as_ptr().expose_provenance())
}

/// All of a few, none of none, and of too many the first ones, in X4's order: the same on every PC.
#[test]
fn boardings_are_read_in_order() {
    assert_eq!(numbers(vector(&[7, 5, 9])).collect::<Vec<_>>(), [7, 5, 9]);
    assert_eq!(numbers(vector(&[])).count(), 0);
    let many: Vec<u64> = (1..=MOST as u64 + 3).collect();
    assert_eq!(numbers(vector(&many)).collect::<Vec<_>>(), many[..MOST]);
    assert_eq!(all_numbers(vector(&many)).collect::<Vec<_>>(), many);
}

/// THE OWNER'S QUESTION ("boarding taking 30 seconds seems really strange"): the sector was opened from the order on, and everybody
/// waited for it. Now it is wanted when the pods have landed, and the fight inside alone waits, while the sector has an owner.
#[test]
fn a_sector_is_wanted_when_the_pods_have_landed() {
    const SECTOR: u64 = 0x18653;
    let by = |phase, own: Decides| wants(phase, SECTOR, |_| own);
    for own in [Decides::Here, Decides::Elsewhere] {
        for phase in 0..4 {
            assert_eq!(by(phase, own), [false, false], "{phase}: ships and pods are on their way");
        }
        assert_eq!([by(4, own), by(5, own)], [[true, true]; 2]);
        assert_eq!(by(6, own), [true, false], "the fight has begun");
    }
    assert_eq!(by(5, Decides::Everyone), [true, false]);
    assert_eq!(wants(5, 0, |_| unreachable!("between two sectors")), [false, false]);
}
