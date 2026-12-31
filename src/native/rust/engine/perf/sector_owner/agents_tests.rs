//! Tests of the crowd's agents of those who stand.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::agents::{agents, each, is_without, mark, way};

/// Where `words` lie.
fn at(words: &[u64]) -> Address {
    Address::new(words.as_ptr().expose_provenance())
}

/// All rooms of X4's map are shown in the order of their keys, a word that is no more ends it, and an empty map has none.
#[test]
fn all_rooms_of_the_map_are_shown() {
    // left, right, key and what stands there are the words 1, 2, 4 and 5
    let node = |left: Address, right: Address, key: u64| {
        [0, left.value() as u64, right.value() as u64, 0, key, key * 16]
    };
    let two = node(Address::NULL, Address::NULL, 2);
    let one = node(Address::NULL, at(&two), 1);
    let five = node(Address::NULL, Address::NULL, 5);
    let three = node(at(&one), at(&five), 3);
    let head = [0, at(&three).value() as u64];
    let mut seen = Vec::new();
    assert!(each(at(&head), |key, helper| {
        seen.push((key, helper.value()));
        true
    }));
    assert_eq!(seen, [(1, 16), (2, 32), (3, 48), (5, 80)]);
    let mut left = 2;
    assert!(!each(at(&head), |_, _| {
        left -= 1;
        left > 0
    }));
    assert_eq!(left, 0);
    assert!(each(at(&[0, 0]), |_, _| unreachable!("no room")));
}

/// Only agents that are at work are shown, each with its place in the list; and a room without a crowd has none.
#[test]
fn only_agents_at_work_are_shown() {
    const WORDS: usize = 0x270 / 8;
    let mut all = [0_u64; 3 * WORDS];
    all[0] = 1;
    all[2 * WORDS] = 1;
    let crowd = [3, at(&all).value() as u64];
    let helper = [0, 0, at(&crowd).value() as u64];
    let seen: Vec<_> = agents(at(&helper)).map(|(index, own)| (index, own.value())).collect();
    assert_eq!(seen, [(0, at(&all).value()), (2, at(&all).value() + 2 * 0x270)]);
    assert_eq!(agents(at(&[0, 0, 0])).count(), 0);
    assert_eq!(agents(at(&[0, 0, at(&[3, 0]).value() as u64])).count(), 0);
}

/// Who has an agent keeps it, the first one too, and X4 has none for somebody no player is near to.
#[test]
fn who_has_no_agent_and_is_near_comes_in() {
    assert!(is_without(-1, 9) && is_without(-1, 11));
    assert!(!is_without(0, 9) && !is_without(5, 11), "they are in it");
    assert!(!is_without(-1, 8) && !is_without(-1, 5), "nobody is near");
}

/// The way on the floor counts and no height, and the number of somebody goes by who, when and where.
#[test]
fn places_are_told_apart() {
    assert!((way([1.0, 5.0, 2.0], [4.0, 9.0, 6.0]) - 5.0).abs() < 1e-6);
    let own = mark(7, 3, [1.0, 0.0, 2.0]);
    assert_eq!(own, mark(7, 3, [1.0, 0.0, 2.0]));
    for other in [mark(8, 3, [1.0, 0.0, 2.0]), mark(7, 4, [1.0, 0.0, 2.0]), mark(7, 3, [1.0, 0.0, 2.5])] {
        assert_ne!(own, other);
    }
}
