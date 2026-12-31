//! What a script did to a table or list of the whole game, on tables made here: no X4 is asked.
extern crate std;
use std::boxed::Box;
use std::vec::Vec;

use x4::Address;
use x4::data::value;
use x4::data::value_table::proposed as table;

use super::shared_tables::{Change, Path, Step, Walk, place};

/// An integer.
fn number(own: u64) -> [u64; 2] {
    [u64::from(value::proposed::TYPE_INTEGER), own]
}

/// Words that stay where they are.
fn stay(words: Vec<u64>) -> Address {
    Address::new(Box::leak(words.into_boxed_slice()).as_mut_ptr().expose_provenance())
}

/// A table with these keys, in their order, and what stands there: each place hangs to the right of the one before.
pub(super) fn table_of(all: &[([u64; 2], [u64; 2])]) -> [u64; 2] {
    let own = stay([0; 12].to_vec());
    own.store_plain::<u32>(1);
    let end = own.offset(table::ANCHOR);
    let mut above = end;
    for (i, &(key, held)) in all.iter().enumerate() {
        let node = stay([above.value() as u64, 0, 0, 0, key[0], key[1], held[0], held[1]].to_vec());
        above.offset(if i == 0 { 8 } else { 16 }).store_plain::<Address>(node);
        above = node;
    }
    let first = if all.is_empty() { end } else { end.offset(8).load_plain::<Address>() };
    own.offset(table::FIRST).store_plain::<Address>(first);
    [u64::from(value::proposed::TYPE_TABLE), own.value() as u64]
}

/// A list of these values.
fn list_of(all: &[[u64; 2]]) -> [u64; 2] {
    let cells = stay(all.iter().flatten().copied().collect());
    let end = cells.value() + all.len() * 16;
    let own = stay([1, 0, 0, cells.value() as u64, end as u64, end as u64].to_vec());
    [u64::from(value::proposed::TYPE_LIST), own.value() as u64]
}

/// A place in X4's tree of names, with this value.
fn name_of(held: [u64; 2]) -> Address {
    let mut words = [0; 11].to_vec();
    [words[9], words[10]] = held;
    stay(words)
}

/// The value `held` where something can look at it.
fn at(held: [u64; 2]) -> Address {
    stay(held.to_vec())
}

/// Integers stand in the order of their numbers.
fn less(a: Address, b: Address) -> bool {
    a.offset(8).load_plain::<u64>() < b.offset(8).load_plain::<u64>()
}

/// Only the end of a list, only places that went, or anything else.
#[test]
fn a_change_of_a_list_is_told_as_little_as_it_can() {
    let of = |had: &[u32], has: &[u32]| Change::of(had.iter().copied(), has.iter().copied());
    assert_eq!(of(&[], &[]), Change::None);
    assert_eq!(of(&[1, 2], &[1, 2]), Change::None);
    assert_eq!(of(&[], &[7]), Change::Came(0));
    assert_eq!(of(&[1, 2], &[1, 2, 2, 3]), Change::Came(2));
    assert_eq!(of(&[1, 2, 3], &[2]), Change::Went);
    assert_eq!(of(&[1, 1, 2], &[1, 2]), Change::Went);
    assert_eq!(of(&[1], &[]), Change::Went);
    assert_eq!(of(&[1, 2], &[2, 1]), Change::Whole);
    assert_eq!(of(&[1, 2], &[2, 3]), Change::Whole);
}

/// A key is found where it stands, and one that is not there is not.
#[test]
fn a_place_is_found_by_its_key() {
    let own = at(table_of(&[(number(2), number(20)), (number(5), number(50)), (number(9), number(90))]));
    let found = |key| place(own, at(number(key)), less).map(|held| held.offset(8).load_plain::<u64>());
    assert_eq!([2, 5, 9].map(found), [Some(20), Some(50), Some(90)]);
    assert_eq!([1, 3, 10].map(found), [None; 3]);
    assert_eq!(place(at(table_of(&[])), at(number(1)), less), None);
}

/// A table three steps below a name is found with its way; one the script holds itself is not. There is one list of ways.
#[test]
fn a_table_is_found_below_its_name() {
    let far = table_of(&[(number(1), number(1))]);
    let list = list_of(&[number(4), far]);
    let near = table_of(&[(number(3), number(3)), (number(8), list)]);
    let own = table_of(&[]);
    let name = name_of(table_of(&[(number(6), near)]));
    let mut walk = Walk::to([far, list, own].iter().map(|held| held[1]));
    walk.look(name.offset(0x48), Path::of(name));
    assert_eq!(walk.walked, 7);
    assert!(walk.path(at(own)).is_none());
    let steps = |held| walk.path(at(held)).expect("a way").steps().to_vec();
    let is_key = |step: Step, own| matches!(step, Step::Key(key) if key.offset(8).load_plain::<u64>() == own);
    let [first, second, third] = steps(far)[..] else {
        panic!("three steps");
    };
    assert!(is_key(first, 6) && is_key(second, 8));
    assert_eq!(third, Step::Place(1, 2));
    assert_eq!(steps(list).len(), 2);
    // One that holds itself ends the walk all the same.
    let own = table_of(&[(number(1), number(0))]);
    let first = Address::new(own[1] as usize).offset(table::FIRST).load_plain::<Address>();
    first.offset(0x30).store_plain::<[u64; 2]>(own);
    let name = name_of(own);
    let mut walk = Walk::to([own[1], 0x10].into_iter());
    walk.look(name.offset(0x48), Path::of(name));
    assert!(walk.walked < 10);
    assert_eq!(walk.path(at(own)).map(|path| path.steps().len()), Some(0));
}
