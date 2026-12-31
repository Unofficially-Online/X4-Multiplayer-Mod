//! The names of what the people of a ship do and keep in mind, in a test's log.
extern crate std;

use std::vec::Vec;

use super::folk::{Aboard, Thing};

/// No thing has the name of another, and a post or an order more than the line knows takes no other kind's.
#[test]
fn every_thing_has_a_name_of_its_own() {
    let hash = 0x1234_5678_9abc_def0;
    let posts = |post: u32| [Thing::Work(post), Thing::Mind(post), Thing::Theirs(post, hash)];
    let orders = |at: u64| [Thing::Order(at), Thing::Number(at)];
    let all = (0..9).flat_map(posts).chain((0..99).flat_map(orders)).chain([Thing::Pilots(hash)]);
    let mut names: Vec<u64> = all.map(Thing::name).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
    assert_eq!([Thing::Order(3), Thing::Mind(2)].map(Thing::name), [0x103, 0x402]);
    assert_eq!([Thing::Pilots(hash), Thing::Theirs(1, hash)].map(Thing::name), [0x1c_def0, 0x3c_def0]);
    assert_eq!(Thing::Order(1 << 20).name(), 0x1ff);
}

/// Whoever is aboard has a name by who they are and by their key, and a thing the number of its heap.
#[test]
fn who_and_what_is_aboard_has_a_name() {
    let key = 0x7_0012_bd1a;
    let who = [Aboard::Told(key), Aboard::Untold(key), Aboard::Player(key)];
    assert_eq!(who.map(Aboard::name), [0x12_bd1a, 0x22_bd1a, 0x32_bd1a]);
    assert_eq!([key, 0x20, 0x3f].map(|key| Aboard::Thing(key).name()), [0x1a, 0, 0x1f]);
}
