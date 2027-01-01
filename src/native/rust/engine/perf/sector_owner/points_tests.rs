//! What is read of X4's map of coordination points, with a map and orders of our own. What X4 does with them no test without a game shows.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::events_tests::stays;
use super::points::{
    BELOW, BY_ITSELF, HOW_FAR, ITS, NUMBER, OF, ORDERS, Point, REACHED, TOP, counts_in, each, how_far, its,
    number_of, told,
};

/// So much of a node, and of an order.
const BYTES: usize = 0x50;

/// Something of X4's.
#[repr(C, align(16))]
pub(super) struct Thing([u64; BYTES / 8]);

impl Thing {
    pub(super) fn new() -> Self {
        Self([0; BYTES / 8])
    }

    /// With this `word` of four bytes at `at`.
    pub(super) fn word(mut self, at: usize, word: u32) -> Self {
        self.0[at / 8] |= u64::from(word) << (8 * (at % 8));
        self
    }

    /// With this `long` at `at`.
    fn long(mut self, at: usize, long: usize) -> Self {
        self.0[at / 8] = long as u64;
        self
    }

    pub(super) fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
}

/// An order that has the point `number` and is so `far`.
pub(super) fn order(number: u32, far: u32) -> Thing {
    Thing::new().word(ITS[1], number).word(HOW_FAR, far)
}

/// A node for a player's point with this `number` and these `orders`, of whom so many have `reached` it.
pub(super) fn node(number: u32, orders: &[Address], reached: u32) -> Thing {
    let first = orders.as_ptr() as usize;
    let own = Thing::new().word(NUMBER, number).word(REACHED, reached);
    own.long(ORDERS[0], first).long(ORDERS[1], first + size_of_val(orders))
}

/// A map whose first node is `top`.
fn map(top: Address) -> Thing {
    Thing::new().long(TOP, top.value())
}

/// What `each` finds there, and whether that is all.
fn all(map: &Thing) -> (Vec<Point>, bool) {
    let mut found = Vec::new();
    let is_whole = each(map.at(), |point| found.push(*point));
    (found, is_whole)
}

/// Every point on both sides of the tree, with what X4 keeps about it.
#[test]
fn every_point_is_found() {
    let orders = [order(2, 3), order(2, 2)];
    let list = [orders[0].at(), orders[1].at()];
    let (low, high) = (node(1, &[], 0), node(3, &[], 0).long(OF, 0x1230).word(BY_ITSELF[1], 1));
    let top = node(2, &list, 1).word(BY_ITSELF[0], 1);
    let top = top.long(BELOW[0], low.at().value()).long(BELOW[1], high.at().value());
    let (mut found, is_whole) = all(&map(top.at()));
    found.sort_by_key(|point| point.number);
    assert!(is_whole);
    assert_eq!(found.iter().map(|point| point.number).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(found.iter().map(Point::count).collect::<Vec<_>>(), [0, 2, 0]);
    assert_eq!(found.iter().map(|point| point.by_itself).collect::<Vec<_>>(), [
        [false, false],
        [true, false],
        [false, true]
    ]);
    assert_eq!((found[1].reached, found[1].of, found[2].of), (1, Address::NULL, Address::new(0x1230)));
    assert_eq!(found[1].orders().collect::<Vec<_>>(), list);
    assert_eq!(list.map(how_far), [3, 2]);
}

/// No map yet holds nothing, and what leads back to itself is no map: the look ends and says so.
#[test]
fn what_is_no_map_has_an_end() {
    assert_eq!(all(&map(Address::NULL)), (Vec::new(), true));
    let mut round = node(1, &[], 0);
    let own = round.at().value();
    round.0[BELOW[0] / 8] = own as u64;
    round.0[BELOW[1] / 8] = own as u64;
    assert!(!all(&map(round.at())).1);
}

/// The number says which point, whose and how far, in whatever order X4 has them, and leaves out who has no name.
#[test]
fn a_points_number_is_the_same_in_any_order() {
    let orders = [order(5, 2), order(5, 3), order(5, 2)];
    let [a, b, c] = [0, 1, 2].map(|i: usize| orders[i].at());
    let named = |order: Address| [(a, 71), (b, 72)].iter().find(|own| own.0 == order).map(|own| own.1);
    let of = |number: u32, list: &[Address]| {
        let node = node(number, list, 0);
        number_of(&all(&map(node.at())).0[0], named)
    };
    assert_eq!(of(5, &[a, b, c]), of(5, &[b, a]));
    assert_ne!(of(5, &[a, b]), of(5, &[a]));
    assert_ne!(of(5, &[a, b]), of(6, &[a, b]));
    assert_eq!(of(5, &[c]), 0);
    let on = order(5, 3);
    let named = |_| Some(71);
    let alone = |own: Address| number_of(&all(&map(node(5, &[own], 0).at())).0[0], named);
    assert_ne!(alone(a), alone(on.at())); // the same order, further on
}

/// The list says the number of a player's point, and for a map that it is reached; of a script's own it says nothing.
#[test]
fn a_list_says_an_orders_point() {
    let says = |order: &Thing| [false, true].map(|is_shown| told(order.at(), is_shown));
    assert_eq!(says(&order(4, 3)), [4, 4 | 1 << 31]);
    assert_eq!(says(&order(4, 2)), [4, 4]);
    assert_eq!(says(&order(4, 3).long(ITS[0], 0x1230)), [0, 0]);
    assert_eq!(says(&Thing::new()), [0, 0]);
}

/// A copy whose owner has reached the point is there, and X4's count has it, too; no other point's count has.
#[test]
fn a_copy_comes_to_its_point() {
    let own = stays(&order(4, 1).0);
    let list = [own];
    let high = stays(&node(5, &[], 0).0);
    let top = stays(&node(4, &list, 1).long(BELOW[1], high.value()).0);
    let map = map(top);
    counts_in(map.at(), own);
    assert_eq!(how_far(own), 3);
    let mut found = all(&map).0;
    found.sort_by_key(|point| point.number);
    assert_eq!(found.iter().map(|point| point.reached).collect::<Vec<_>>(), [2, 0]);
}

/// An order without a point, with a player's and with one of a script's.
#[test]
fn an_order_says_its_point() {
    assert_eq!(its(Thing::new().at()), None);
    assert_eq!(its(order(4, 1).at()), Some((Address::NULL, 4)));
    assert_eq!(its(Thing::new().long(ITS[0], 0x1230).at()), Some((Address::new(0x1230), 0)));
}
