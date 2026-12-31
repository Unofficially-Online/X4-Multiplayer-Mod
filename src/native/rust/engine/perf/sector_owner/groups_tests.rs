//! A leader's group of escorts, from the owner to PCs that have another one or none, in memory laid out as X4's.
extern crate std;

use std::vec::Vec;

use x4::data::component;
use x4::{Address, Cell};

use super::events_tests::{THERE, stays};
use super::groups::{self, Groups};
use super::values::{Reader, Writer};

/// Bytes from a group to where its holders are counted, and to its objects.
const HOLDERS: usize = 0x20;
/// See `HOLDERS`.
const OBJECTS: usize = 0x38;

/// Give `group` these objects.
fn set(group: Address, objects: &[u64]) {
    let first = stays(objects).value() as u64;
    group.offset(OBJECTS).store_plain::<[u64; 2]>([first, first + objects.len() as u64 * 8]);
}

/// The objects of the group a value holds.
pub(super) fn of(held: Address) -> Vec<u64> {
    let [first, end] = held.offset(OBJECTS - HOLDERS).load_plain::<[usize; 2]>();
    (first..end).step_by(8).map(|at| Address::new(at).load_plain::<u64>()).collect()
}

/// A group with these objects, as a value holds it.
pub(super) fn group(objects: &[u64]) -> Address {
    let own = stays(&[0; 0x90 / 8]);
    own.offset(HOLDERS).store_plain::<u32>(1);
    set(own, objects);
    own.offset(HOLDERS)
}

/// X4 puts an object into a group.
extern "C" fn join(group: Address, object: Address, _: usize, _: u8) -> u8 {
    let mut all = of(group.offset(HOLDERS));
    all.push(object.value() as u64);
    set(group, &all);
    1
}

/// X4 takes it out.
extern "C" fn part(group: Address, object: Address) {
    let all: Vec<u64> =
        of(group.offset(HOLDERS)).into_iter().filter(|&own| own != object.value() as u64).collect();
    set(group, &all);
}

/// X4's functions; an object's key is where it stands, 0: it is not here.
pub(super) const GROUPS: Groups = Groups {
    construct: |memory| {
        set(memory, &[]);
        memory
    },
    join,
    part,
    find: |key| (key != 0).then(|| Address::new(key as usize)),
};

/// An object; `known`: every PC has it.
pub(super) fn object(known: bool) -> u64 {
    let own = stays(&[0; 4]);
    let at = own.value() as u64;
    own.offset(component::RUNTIME_ID.offset).store_plain::<u64>(if known { at } else { 1 });
    at
}

/// The key of a runtime ID.
pub(super) fn key(runtime: u64) -> Option<u64> {
    (runtime != 1).then_some(runtime)
}

/// The words for the group a value holds.
fn sent(held: Address) -> Vec<u8> {
    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, key, |_| ());
    groups::write(held, &mut to);
    room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect()
}

/// The owner's order is everybody's; who left is out, who came is in, and the group is the one it was.
#[test]
fn a_group_is_the_owners_everywhere() {
    let [a, b, c, left] = [(); 4].map(|()| object(true));
    let owner = group(&[c, object(false), a, b]);
    let words = sent(owner);
    for own in [owner, group(&[a, left, c]), group(&[]), group(&[left])] {
        let mut from = Reader(&words);
        assert_eq!(GROUPS.make(own, &THERE, &mut from), Some(own));
        assert!(from.0.is_empty());
        assert_eq!(of(own), [c, a, b]);
        assert_eq!(own.load_plain::<u32>(), 1);
    }
    let made = GROUPS.make(Address::NULL, &THERE, &mut Reader(&words)).expect("a new one");
    assert_eq!((of(made), made.load_plain::<u32>()), (Vec::from([c, a, b]), 1));
}

/// Nobody left; what is not here is left out; half the words are no group, nor is one with too many.
#[test]
fn what_is_no_group_is_none() {
    let a = object(true);
    let own = group(&[a]);
    assert_eq!(GROUPS.make(own, &THERE, &mut Reader(&sent(group(&[])))), Some(own));
    assert_eq!(of(own), []);
    let words = [2_u64 << 32, 0, a].map(u64::to_le_bytes).concat();
    assert_eq!(GROUPS.make(own, &THERE, &mut Reader(&words[4..])), Some(own));
    assert_eq!(of(own), [a]);
    let words = sent(own);
    for length in (0..words.len()).step_by(4) {
        assert_eq!(GROUPS.make(own, &THERE, &mut Reader(&words[..length])), None);
    }
    assert!(groups::is_told(own) && !groups::is_told(Address::NULL));
    assert!(!groups::is_told(group(&[a; 129])));
}
