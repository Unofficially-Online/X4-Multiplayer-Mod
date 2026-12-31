//! A thing that came into another zone on one PC alone, and what scripts hear of it.
extern crate std;
use std::{vec, vec::Vec};

use x4::Address;
use x4::data::component;

use super::attention::Kind::{Inherits, Outer};
use super::attention::{chain, chain_by, level_of};
use super::rezoned::List;

/// A made up thing in `parent`.
fn thing(parent: Address) -> Address {
    let own = vec![parent.value() as u64; component::PARENT.offset / 8 + 1];
    Address::new(own.leak().as_ptr() as usize)
}

/// The scene of both games: a wreck in tow lies in a zone in view of a player on one PC, and still in its old one on the other. By
/// the zone each PC has it in the scripts hear 5 on one and 7 on the other; by its old zone both hear 7, until its owner has told it.
#[test]
fn a_wreck_in_tow_is_as_near_everywhere() {
    let sector = thing(Address::NULL);
    let [old, new] = [thing(sector), thing(sector)];
    let [here, there] = [thing(new), thing(old)];
    let level = |all: Vec<Address>, told: Option<i32>| {
        let of = |at: Address| match [old, new, sector].iter().position(|&own| own == at) {
            Some(0) => (Some(7), Outer),
            Some(_) => (Some(5), Outer),
            None => (told, Inherits),
        };
        level_of(all.into_iter().map(of)).0
    };
    assert_eq!((level(chain(here).collect(), None), level(chain(there).collect(), None)), (5, 7));
    let instead = |own: Address| (own == here).then_some(old);
    assert!(chain_by(here, instead).eq([here, old, sector]));
    assert_eq!(level(chain_by(here, instead).collect(), None), 7);
    let told = Some(6);
    assert_eq!((level(chain(here).collect(), told), level(chain(there).collect(), told)), (6, 6));
}

/// The first zone counts, for the others have it there; a word of its owner ends that, the end of the sector, or another sector.
#[test]
fn the_first_zone_counts_until_it_is_told() {
    let all = List::<2>::new();
    assert_eq!((all.leaves((1, 10, 100)), all.leaves((1, 10, 101))), (Some(true), None));
    assert_eq!((all.zone_of(1, 10), all.zone_of(1, 11), all.zone_of(2, 10)), (Some(100), None, None));
    assert_eq!(all.leaves((1, 11, 102)), Some(true));
    assert_eq!((all.zone_of(1, 10), all.zone_of(1, 11)), (None, Some(102)));
    assert_eq!((all.leaves((2, 11, 103)), all.leaves((3, 12, 104))), (Some(true), Some(false)));
    all.stay(|own| own.0 != 1);
    assert_eq!((all.zone_of(1, 11), all.zone_of(2, 11)), (None, Some(103)));
    all.stay(|own| own.1 != 11);
    assert_eq!((all.zone_of(2, 11), all.leaves((3, 12, 104))), (None, Some(true)));
}
