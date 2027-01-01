//! Who is in no published list, and how long is waited for them.
extern crate std;
use std::vec::Vec;

use x4::Address;
use x4::data::component;

use super::published::{Lacking, WITHIN, Waits, is_listed};

/// A thing of X4, as far as the lists go.
type Thing = [u64; 0x200 / 8];

fn address(of: &Thing) -> Address {
    Address::new(of.as_ptr().expose_provenance())
}

/// What holds `listed` by the set at `set`, and nothing by the other one.
fn holder(listed: &[u64], set: usize) -> Thing {
    let mut own = [0; 0x200 / 8];
    let at = (component::proposed::VIEW_CHILDREN + set) / 8;
    let from = listed.as_ptr().expose_provenance() as u64;
    own[at] = from;
    own[at + 1] = from + size_of_val(listed) as u64;
    own
}

/// A thing that hangs on `on`.
fn hanging(on: &Thing) -> Thing {
    let mut own = [0; 0x200 / 8];
    own[component::PARENT.offset / 8] = address(on).value() as u64;
    own
}

/// The ship hangs on its dock, but X4's thread goes by what is published of that, and by one of two sets of it.
#[test]
fn a_docked_ship_is_listed_only_where_the_set_that_is_read_has_it() {
    let mut list: Vec<u64> = [7, 0, 9].into();
    let second = component::VIEW_CACHE_STRIDE;
    let dock = holder(&list, second);
    let (ship, other) = (hanging(&dock), hanging(&dock));
    list[1] = address(&ship).value() as u64;
    assert!(is_listed(address(&ship), second));
    assert!(!is_listed(address(&ship), 0), "the other set has none");
    assert!(!is_listed(address(&other), second));
    assert!(!is_listed(address(&[0; 0x200 / 8]), second), "it hangs on nothing");
}

/// Those that wait are asked once, when their time is over, and one without room changes nothing.
#[test]
fn a_ship_is_asked_once_when_its_time_is_over() {
    let waits = Waits::<2>::new();
    let one = |ship, since| Lacking { ship, on: 1, since };
    [one(5, 100), one(6, 103), one(7, 103)].into_iter().for_each(|own| waits.add(own));
    assert_eq!(waits.over(99 + WITHIN, |_| true), 0, "too early");
    assert_eq!(waits.over(100 + WITHIN, |own| own.ship == 5), 1);
    assert_eq!(waits.over(100 + WITHIN, |_| true), 0, "it is gone, and the other one waits");
    assert_eq!(waits.over(103 + WITHIN, |own| own.ship != 6), 0, "listed by now");
    assert_eq!(waits.over(200, |_| true), 0, "none is left");
}
