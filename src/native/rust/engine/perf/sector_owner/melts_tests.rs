//! Which modules' events are left out, which have come, and what lies in one that counts nowhere yet.
use x4::Address;

use super::Decides;
use super::melts::{Modules, leave_out};

/// A module is one of them until it is asked for once; nobody's number never is.
#[test]
fn a_module_is_taken_once() {
    let all = Modules::<4>::new();
    assert!(!all.take(7) && !all.take(0));
    assert!(all.add(7) && all.add(8));
    // The same wreck told twice is one event still.
    assert!(all.add(7));
    assert!(all.take(7) && !all.take(7));
    assert!(all.take(8));
}

/// With no place left it says so, and those that are there stay; a place that is free again is used.
#[test]
fn there_is_room_for_so_many() {
    let all = Modules::<2>::new();
    assert!(all.add(1) && all.add(2));
    assert!(!all.add(3) && all.add(2));
    assert!(all.take(1) && all.add(3));
    assert!(all.take(2) && all.take(3) && !all.take(1));
}

/// THE FAULT: a wreck made while its sector had an owner has no number all PCs share, so it was taken for one only this PC has,
/// and was melted down here alone. Both ends that are told go by the name every PC knows.
#[test]
fn a_wreck_made_under_an_owner_is_told() {
    let own = include_str!("melts.rs");
    let told = "let what = names(module, wreck);";
    assert_eq!(own.matches(told).count(), 2);
    assert_eq!(own.matches("ASKS.ask(").count(), 2);
    assert!(own.contains("leave::key_told(runtime_of(own))"));
}

/// What X4 finds in the module at `module`: a list, and the node of the tie, whose own end is the module's.
fn found_in(node: &mut [usize; 9], module: usize) -> [usize; 5] {
    node[5] = module;
    [1, node.as_ptr().expose_provenance(), 3, 0, 0]
}

/// The wreck in a module of an owned sector is no ware of its station yet, on the owner's PC and on the others.
#[test]
fn a_wreck_of_an_owned_sector_does_not_count_before_it_is_melted() {
    for (whose, is_out) in [(Decides::Here, true), (Decides::Elsewhere, true), (Decides::Everyone, false)] {
        let mut node = [0; 9];
        let mut found = found_in(&mut node, 0x700);
        let asked = core::cell::Cell::new(0);
        let of = |module: Address| {
            asked.set(module.value());
            whose
        };
        assert_eq!(leave_out(Address::new(found.as_mut_ptr().expose_provenance()), of), is_out);
        assert_eq!((asked.get(), found[0] == 0), (0x700, is_out));
    }
}

/// An empty module asks nobody whose it is.
#[test]
fn nothing_in_a_module_stays_nothing() {
    let found = [0usize; 5];
    let place = Address::new(found.as_ptr().expose_provenance());
    assert!(!leave_out(place, |_| unreachable!()));
}
