//! The order in which a ship goes through what is around it: the same on two PCs whose numbers are not.
extern crate std;
use std::vec::Vec;

use super::around::{Seen, put_in_order};
use crate::perf::battle_avoid::AvoidanceContact;

/// A list as X4 makes it: in the order of the numbers. The radius says which thing it is.
fn list(things: &[(u64, u64)]) -> Vec<AvoidanceContact> {
    let mut made: Vec<_> =
        things.iter().map(|&(id, thing)| AvoidanceContact::plain(id, thing as f32)).collect();
    made.sort_by_key(|own| own.id);
    made
}

/// Two ships made under an owner have the numbers 900 and 901 here and the other way round there.
#[test]
fn two_pcs_go_through_the_same_things_in_one_order() {
    let keys = |here: bool| {
        move |id: u64| match id {
            5 | 6 => (id * 10, false),
            900 => (if here { 7_000 } else { 8_000 }, true),
            901 => (if here { 8_000 } else { 7_000 }, true),
            _ => (0, false),
        }
    };
    let mut one = list(&[(5, 1), (6, 2), (900, 3), (901, 4), (7, 5)]);
    let mut two = list(&[(5, 1), (6, 2), (901, 3), (900, 4), (7, 5)]);
    let order = |list: &[AvoidanceContact]| list.iter().map(|own| own.radius as u64).collect::<Vec<_>>();
    assert_ne!(order(&one), order(&two), "THE FAULT: the order of X4's numbers");
    assert_eq!(put_in_order(&mut one, keys(true)), Seen { own: 2, turned: false, unnamed: 1 });
    assert_eq!(put_in_order(&mut two, keys(false)), Seen { own: 2, turned: true, unnamed: 1 });
    assert_eq!(order(&one), [5, 1, 2, 3, 4], "what has no key stands first");
    assert_eq!(order(&one), order(&two));
    assert!(one.iter().chain(&two).all(|own| own.note() == 0), "nothing of ours stays in X4's list");
}
