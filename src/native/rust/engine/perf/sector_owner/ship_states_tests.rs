extern crate std;

use std::vec::Vec;

use super::fences;
use super::ship_states::{told, word};

#[test]
fn a_part_that_rests_is_told_once_and_one_on_its_way_twice() {
    let of = |states| told(0x4fa10, 7, states).collect::<Vec<_>>();
    assert_eq!(of([5, 5]), [(0x4_fa10_007, 5)]);
    assert_eq!(of([5, 0]), [(0x4_fa10_007, 5)]);
    assert_eq!(of([5, 6]), [(0x4_fa10_007, 5), (0x1000_0000_4fa1_0007, 6)]);
}

#[test]
fn two_states_of_a_door_have_different_words() {
    assert_ne!(word(fences::state(b"dockingbay_open")), word(fences::state(b"dockingbay_closed")));
    assert_eq!(word(0x0001_0002_0004_0008), 15);
}
