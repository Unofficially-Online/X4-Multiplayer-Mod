//! Which parts of a ship a shield group belongs to is asked of everything that hangs on it.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;
use x4::data::{component, destructible};

use super::drained::is_held;

/// The words at a place of their own, which stays.
fn stays(words: Vec<usize>) -> [usize; 2] {
    let own: &'static mut [usize] = Box::leak(words.into_boxed_slice());
    [own.as_ptr() as usize, own.as_ptr() as usize + own.len() * 8]
}

/// A thing that points to the shield group `group`, 0: to none, with these `children` in X4's table of them.
fn thing(group: usize, children: &[Address]) -> Address {
    let [from, to] = stays(children.iter().map(|own| own.value()).collect());
    let [first, end] = stays(vec![from, to, to, 0]);
    let [table, _] = stays(vec![0, first, end, end, 0]);
    let mut own = vec![0; destructible::SHIELD_GROUP / 8 + 1];
    own[component::CHILDREN / 8] = table;
    own[destructible::SHIELD_GROUP / 8] = group;
    Address::new(stays(own)[0])
}

/// The ship itself, a part of it, and a part of that part; what nothing points to is nobody's.
#[test]
fn a_group_is_held_by_whatever_hangs_on_the_ship() {
    let [own, outer, inner, loose] = [0x1000, 0x2000, 0x3000, 0x4000];
    let gun = thing(inner, &[]);
    let turret = thing(outer, &[gun]);
    let ship = thing(own, &[thing(0, &[]), turret]);
    let held = [own, outer, inner, loose].map(|group| is_held(ship, Address::new(group)));
    assert_eq!(held, [true, true, true, false]);
    assert!(!is_held(gun, Address::new(own)));
}
