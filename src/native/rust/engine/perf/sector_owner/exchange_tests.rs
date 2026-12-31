//! The groups that wait for the crates of this PC's asks, and what a script hears it threw out. X4's own part runs in the
//! game only.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::exchange::{Groups, Out, ROOM, WARES};

/// Which groups the end of the ask `serial` lets go.
fn ended(groups: &Groups, serial: u64) -> Vec<usize> {
    let mut all = Vec::new();
    groups.done(serial, |group| all.push(group.value()));
    all
}

#[test]
fn a_group_gets_what_its_own_asks_bring_and_waits_for_the_last() {
    let groups = Groups::new();
    assert!(groups.add(Address::new(0x100), (4, 6)) && groups.add(Address::new(0x200), (7, 7)));
    let whose = |serial| groups.of(serial).map(|group| group.value());
    assert_eq!([3, 4, 6, 7, 8].map(whose), [None, Some(0x100), Some(0x100), Some(0x200), None]);
    assert!(ended(&groups, 5).is_empty());
    assert_eq!(whose(6), Some(0x100));
    assert_eq!(ended(&groups, 6), [0x100]);
    assert_eq!([6, 7].map(whose), [None, Some(0x200)]);
    assert_eq!(ended(&groups, 7), [0x200]);
    assert!(ended(&groups, 7).is_empty());
}

#[test]
fn one_whose_end_was_never_heard_goes_with_a_later_one() {
    let groups = Groups::new();
    assert!(groups.add(Address::new(0x100), (1, 2)) && groups.add(Address::new(0x200), (9, 9)));
    assert_eq!(ended(&groups, 5), [0x100]);
    assert_eq!(ended(&groups, 9), [0x200]);
}

#[test]
fn there_is_room_for_so_many_and_again_when_they_are_done() {
    let groups = Groups::new();
    assert!((1..=ROOM as u64).all(|i| groups.add(Address::new(i as usize), (i, i))));
    assert!(!groups.add(Address::new(0x100), (99, 99)));
    assert_eq!(ended(&groups, 1), [1]);
    assert!(groups.add(Address::new(0x100), (99, 99)));
}

/// X4's vector of values gets `count` empty ones.
extern "C" fn resize(vector: Address, count: usize) {
    let first = std::vec![0u64; count * 2].leak().as_mut_ptr().expose_provenance();
    vector.store_plain::<[usize; 2]>([first, first + count * 16]);
}

/// A script's value that holds a list of X4's with the values between `first` and `end`.
fn value_with_list(first: usize, end: usize) -> Address {
    let list = [1, 0, 0, first, end, end].to_vec().leak().as_mut_ptr().expose_provenance();
    Address::new([0x56, list].to_vec().leak().as_mut_ptr().expose_provenance())
}

/// The type and the lower half of each value in the list the value at `own` holds.
fn values_of(own: Address) -> Vec<(u64, u64)> {
    let list = own.offset(8).load_plain::<Address>();
    let [first, end] = list.offset(0x18).load_plain::<[usize; 2]>();
    let all = (first..end).step_by(16).map(|at| Address::new(at).load_plain::<[u64; 2]>());
    all.map(|[kind, held]| (kind, held)).collect()
}

#[test]
fn a_script_hears_which_wares_it_threw_out_and_how_much_of_each() {
    let out = Out::new();
    out.add(Address::new(0x7000), 40);
    out.add(Address::new(0x8000), 7);
    let [wares, amounts] = [value_with_list(0, 0), value_with_list(0, 0)];
    assert!(out.tell(wares, false, resize) && out.tell(amounts, true, resize));
    assert_eq!(values_of(wares), [(0x47, 0x7000), (0x47, 0x8000)]);
    assert_eq!(values_of(amounts), [(1, 40), (1, 7)]);
}

#[test]
fn what_x4_says_itself_stays_and_no_list_is_no_list() {
    let out = Out::new();
    let empty = value_with_list(0, 0);
    assert!(!out.tell(empty, false, resize), "nothing was thrown out");
    out.add(Address::new(0x7000), 40);
    let first = [0x47u64, 0x9000].to_vec().leak().as_mut_ptr().expose_provenance();
    let own = value_with_list(first, first + 16);
    assert!(!out.tell(own, false, resize));
    assert_eq!(values_of(own), [(0x47, 0x9000)]);
    let nothing = [0u64; 2];
    assert!(!out.tell(Address::new(nothing.as_ptr().expose_provenance()), true, resize));
}

#[test]
fn more_wares_than_there_is_room_for_are_left_out() {
    let out = Out::new();
    (1..=WARES + 3).for_each(|i| out.add(Address::new(i * 0x100), i as u32));
    let own = value_with_list(0, 0);
    assert!(out.tell(own, true, resize));
    let all = values_of(own);
    assert_eq!((all.len(), all.last()), (WARES, Some(&(1, WARES as u64))));
}
