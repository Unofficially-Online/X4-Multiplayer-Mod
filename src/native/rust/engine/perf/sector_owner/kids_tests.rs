//! Children in one order: in the lists, with empty places, in the views, and what is left alone.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;
use x4::data::component::{
    self,
    slot::{IS_CLASS, IS_REAL_CLASS},
};

use super::kids::{self, Did};

/// Where the two views have the children.
const VIEWS: [usize; 2] = [0xf0, 0x170];
/// Where their flags are.
const FLAGS: [usize; 2] = [0x11c, 0x19c];
/// Words an object of the tests has.
const WORDS: usize = 0x1a0 / 8;

/// An object with these lists of children, 0: an empty place, and these children in its views; it stays.
fn object(lists: &[&[usize]], views: [&[usize]; 2]) -> Address {
    let ends = |own: &[usize]| {
        let own: &'static mut [usize] = Box::leak(own.to_vec().into_boxed_slice());
        [own.as_ptr() as usize, own.as_ptr() as usize + own.len() * 8]
    };
    let blocks: Vec<usize> =
        lists.iter().map(|own| ends(own)).flat_map(|[from, to]| [from, to, to, 0]).collect();
    let [from, to] = ends(&blocks);
    let [table, _] = ends(&[0, from, to, 0, 0]);
    let mut own = vec![0usize; WORDS];
    own[component::CHILDREN / 8] = table;
    for (at, view) in VIEWS.into_iter().zip(views) {
        own[at / 8..at / 8 + 2].copy_from_slice(&ends(view));
    }
    Address::new(ends(&own)[0])
}

/// What stands in the list with its ends at `ends`.
fn list(ends: Address) -> Vec<usize> {
    let [from, to] = ends.load_plain::<[usize; 2]>();
    (from..to).step_by(8).map(|place| Address::new(place).load_plain::<usize>()).collect()
}

/// What stands in the lists of `own`, and in its views.
fn all(own: Address) -> (Vec<Vec<usize>>, [Vec<usize>; 2]) {
    let table = own.offset(component::CHILDREN).load_plain::<Address>();
    let [from, to] = table.offset(8).load_plain::<[usize; 2]>();
    let lists = (from..to).step_by(32).map(|block| list(Address::new(block))).collect();
    (lists, VIEWS.map(|view| list(own.offset(view))))
}

/// The key of a child of the tests: 1000 less its address; one over 900 has none.
fn key(child: Address) -> Option<u64> {
    (child.value() <= 900).then(|| 1000 - child.value() as u64)
}

/// All of them come and go.
fn all_go(_: Address) -> bool {
    true
}

/// All of them are in the number.
fn in_order(
    of: Address,
    key: impl Fn(Address) -> Option<u64>,
    comes_and_goes: impl Fn(Address) -> bool,
) -> Option<Did> {
    kids::in_order(of, key, comes_and_goes, |_| true)
}

/// Each list for itself, empty places stay, one without a key goes behind the others; both views get the same.
#[test]
fn children_stand_by_their_keys() {
    let had: &[usize] = &[7, 950, 9, 8, 3, 5];
    let own = object(&[&[], &[7, 0, 950, 9, 0, 8], &[3, 5]], [had, had]);
    let did = in_order(own, key, all_go).unwrap();
    assert_eq!((did.sorted, did.moved, did.alone, did.older), (2, 6, 1, 0));
    let new = vec![9, 8, 7, 950, 5, 3];
    let lists = vec![vec![], vec![9, 0, 8, 7, 0, 950], vec![5, 3]];
    assert_eq!(all(own), (lists.clone(), [new.clone(), new]));
    // The second time nothing moves, and the sum is the same.
    let again = in_order(own, key, all_go).unwrap();
    assert_eq!(again, Did { moved: 0, ..did });
    assert_eq!(all(own).0, lists);
}

/// Two PCs where the same children came in another order, one of them with one of its own, end alike.
#[test]
fn two_pcs_end_alike() {
    let [here, there] = [&[4usize, 6, 5][..], &[5, 910, 4, 0, 6]]
        .map(|own| in_order(object(&[own], [&[], &[]]), key, all_go).unwrap());
    assert_eq!(here.sum, there.sum);
    assert_ne!(here.sum, in_order(object(&[&[4, 5]], [&[], &[]]), key, all_go).unwrap().sum);
}

/// Zones that were made while the sector had an owner came in another order on each PC: they stand alike only when their own
/// keys count, not when they are taken for things without one.
#[test]
fn what_was_made_under_an_owner_stands_alike() {
    let on_both = |key: fn(Address) -> Option<u64>| {
        [&[950usize, 4, 920][..], &[4, 920, 950]].map(|came| {
            let own = object(&[came], [&[], &[]]);
            in_order(own, key, all_go).unwrap();
            all(own).0
        })
    };
    let [here, there] = on_both(|own| Some(own.value() as u64));
    assert_eq!((&here, &here[0]), (&there, &vec![4, 920, 950]));
    let [here, there] = on_both(key);
    assert_ne!(here, there);
}

/// A walker who goes on by one PC's word hangs on another room there: he stands in the order of keys, and in no number.
#[test]
fn who_goes_by_a_word_is_in_no_number() {
    let [with, without] = [&[4usize, 6, 5][..], &[5, 4]].map(|came| {
        let own = object(&[came], [&[], &[]]);
        let did = kids::in_order(own, key, all_go, |child| child.value() != 6).unwrap();
        (did.sum, all(own).0)
    });
    assert_eq!((with.0, &with.1[0], &without.1[0]), (without.0, &vec![6, 5, 4], &vec![5, 4]));
    assert_ne!(with.0, in_order(object(&[&[4, 6, 5]], [&[], &[]]), key, all_go).unwrap().sum);
}

/// A view that has other children, or in another order, is X4's to copy: it is not touched.
#[test]
fn an_older_view_is_left_to_x4() {
    let own = object(&[&[1, 2, 3]], [&[1, 2], &[2, 1, 3]]);
    own.offset(FLAGS[1]).store_plain(0x12u32);
    let did = in_order(own, key, all_go).unwrap();
    assert_eq!((did.older, did.stuck), (2, 1), "X4 means to copy one of them");
    assert_eq!(all(own), (vec![vec![3, 2, 1]], [vec![1, 2], vec![2, 1, 3]]));
}

/// A ship's weapons stay as they are, beside a list with a ship in it; their order shows in a number of its own.
#[test]
fn parts_stay() {
    let is_ship = |child: Address| child.value() == 5;
    let did_with = |weapons: &[usize]| {
        let had = [weapons, &[3, 5]].concat();
        let own = object(&[weapons, &[3, 5]], [&had, &had]);
        let did = in_order(own, key, is_ship).unwrap();
        let new = [weapons, &[5, 3]].concat();
        assert_eq!(all(own), (vec![weapons.to_vec(), vec![5, 3]], [new.clone(), new]));
        assert_eq!((did.sorted, did.moved, did.alone), (1, 2, 0));
        did
    };
    let (one, other) = (did_with(&[7, 950, 9]), did_with(&[9, 7, 950]));
    assert!(one.sum == other.sum && one.parts != other.parts);
    let own = object(&[&[7, 9]], [&[7, 9], &[]]);
    let did = in_order(own, key, is_ship).unwrap();
    assert_eq!((did.sorted, did.moved, did.older), (0, 0, 0));
    assert_eq!(all(own).0, [[7, 9]]);
}

/// THE FAULT, names415-0592: three ships in the store of a dock, of which X4 says that they are none, counted as its parts, and
/// their list stayed in the order in which each PC had put them there.
#[test]
fn a_ship_that_does_not_work_comes_and_goes() {
    type Is = extern "C" fn(Address, i32) -> u8;
    extern "C" fn no(_: Address, _: i32) -> u8 {
        0
    }
    extern "C" fn is_ship(_: Address, class: i32) -> u8 {
        (class == 0x75).into()
    }
    let goes = |made: Is| {
        let mut table = [0u64; 574];
        table[IS_CLASS.offset() / 8] = no as Is as usize as u64;
        table[IS_REAL_CLASS.offset() / 8] = made as usize as u64;
        let own = [table.as_ptr() as u64];
        kids::comes_and_goes(Address::new(own.as_ptr() as usize))
    };
    assert!(goes(is_ship));
    assert!(!goes(no), "a weapon");
}

/// No children, one, and lists that are not as X4 has them.
#[test]
fn nothing_to_do() {
    let bare = Address::new(Box::leak(Box::new([0usize; WORDS])).as_ptr() as usize);
    assert_eq!(in_order(bare, key, all_go), Some(Did::default()));
    let did = in_order(object(&[&[4]], [&[], &[4]]), key, all_go).unwrap();
    assert_eq!((did.sorted, did.moved, did.older), (1, 0, 0));
    let odd = object(&[&[2, 1]], [&[], &[]]);
    let table = odd.offset(component::CHILDREN).load_plain::<Address>();
    let block = table.offset(8).load_plain::<Address>();
    block.offset(8).store_plain(block.load_plain::<usize>() + 9);
    assert_eq!(in_order(odd, key, all_go), None);
}
