//! Tests of the one order the parts of a body stand in.
extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::part_order::in_order;

/// Words of X4's memory that stay for good.
fn block(words: &[usize]) -> Address {
    Address::new(Box::leak(words.to_vec().into_boxed_slice()).as_ptr().expose_provenance())
}

/// The ship, by its runtime ID here: 1. All others have a key, but for those from 900 on.
pub(super) const SHIP: u64 = 1;
/// The key of the thing with this runtime ID: the higher the ID, the lower the key.
fn key(own: u64) -> Option<u64> {
    (own < 900).then(|| 1_000 - own)
}

/// A shape with a part of each of the things `of`, its place in X4's list its pose; 0: a part that is of no thing.
pub(super) fn compound(of: &[u64]) -> Address {
    let mut list = Vec::new();
    for (at, &of) in of.iter().enumerate() {
        let mut part = vec![0; 9];
        part[3] = if of == 0 { 0x0202 } else { 0x1002 };
        part[5] = of as usize;
        list.extend([block(&part).value(), at + 1, 0, 0, 0]);
    }
    let mut own = vec![0; 14];
    (own[10], own[12]) = (of.len(), block(&list).value());
    block(&own)
}

/// What `in_order` says, how many bounds were worked out anew, and the poses as they stand behind it.
fn done(of: &[u64]) -> (Option<bool>, u32, Vec<usize>) {
    let own = compound(of);
    let mut bounds = 0;
    let did = in_order(own, SHIP, key, |many| bounds = many);
    let list = own.offset(0x60).load_plain::<Address>();
    (did, bounds, (0..of.len()).map(|at| list.offset(at * 40 + 8).load_plain::<usize>()).collect())
}

/// suit64-first, steps 5,051 to 5,315: the bridge (7) stood before a dock (8) on one PC, and on the other behind all, for X4 had
/// taken its parts out and put them in again. Both have one order behind it, and the parts of one thing stay as they are.
#[test]
fn a_bridge_put_in_again_stands_as_on_the_other() {
    let things = |of: &[u64]| {
        let (did, bounds, poses) = done(of);
        (did, bounds, poses.into_iter().map(|at| of[at - 1]).collect::<Vec<_>>())
    };
    let want = [1, 1, 8, 7, 7, 5].to_vec();
    assert_eq!(things(&[1, 1, 7, 7, 8, 5]), (Some(true), 6, want.clone()));
    assert_eq!(things(&[1, 1, 8, 5, 7, 7]), (Some(true), 6, want));
    assert_eq!(done(&[7, 1, 7, 1]).2, [2, 4, 1, 3], "each thing's own parts as they stood");
}

/// Most bodies stand in order already, and nothing is written or worked out for them.
#[test]
fn what_is_in_order_is_left() {
    for of in [&[][..], &[7], &[1, 1, 1], &[1, 8, 7, 7, 5], &[7, 7], &[1, 7, 901, 900]] {
        let (did, bounds, poses) = done(of);
        assert_eq!((did, bounds), (Some(false), 0), "{of:?}");
        assert!(poses.into_iter().eq(1..=of.len()), "{of:?}");
    }
}

/// What all PCs have no key for stands last, as X4 has it, and what is of no thing with what the body is of.
#[test]
fn what_has_no_key_stands_last() {
    assert_eq!(done(&[901, 7, 900, 1]).2, [4, 2, 1, 3]);
    assert_eq!(done(&[7, 0, 1]).2, [2, 3, 1]);
}

/// A list X4 has otherwise is not touched.
#[test]
fn what_cannot_be_read_is_left() {
    let mut own = vec![0; 14];
    own[10] = 3;
    let none = |_: u32| panic!("nothing was moved");
    assert_eq!(in_order(block(&own), SHIP, key, none), None);
    (own[10], own[12]) = (1 << 14, block(&[0; 5]).value());
    assert_eq!(in_order(block(&own), SHIP, key, none), None);
}
