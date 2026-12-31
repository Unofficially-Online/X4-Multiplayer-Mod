//! Who is aboard, as X4's list says it. X4's own part runs in the game only.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::people::{aboard, price};

#[test]
fn everybody_aboard_is_noted_by_seed_and_work() {
    // The macro, the seed, the work with the skills, when it comes.
    let people = [[0x7000u64, 0x51, 0x0403_0000_0002, 0], [0x7000, 0x52, 0x0101_0000_0001, 0x4059]];
    let first = people.as_ptr().expose_provenance();
    let list = [first, first + size_of_val(&people), 0];
    let at = Address::new(list.as_ptr().expose_provenance());
    assert_eq!(aboard(at).collect::<Vec<_>>(), [(0x51, 0x0403_0000_0002), (0x52, 0x0101_0000_0001)]);
    let none = [first, first, 0];
    assert_eq!(aboard(Address::new(none.as_ptr().expose_provenance())).count(), 0);
}

#[test]
fn those_who_did_not_come_cost_what_x4_says() {
    // What they do, their number, somebody by name, the price of each.
    let some = |many: u64, price: u64| [0x1_0000_0002u64, 0, 0x3_0000_0000 | many, 0, price];
    let list = [some(3, 25_000), some(0, 90_000), some(1, 700)];
    let first = list.as_ptr().expose_provenance();
    assert_eq!(price([first, first + size_of_val(&list)]), 3 * 25_000 + 90_000 + 700);
    assert_eq!(price([first, first]), 0);
    assert_eq!(price([0, 0]), 0);
}
