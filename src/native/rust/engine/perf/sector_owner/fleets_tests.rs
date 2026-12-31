//! Which groups a commander has. X4's own part runs in the game only.
use x4::Address;
use x4::data::controllable::proposed::{GROUP_ASSIGNMENT, GROUP_BYTES, GROUP_COUNT, GROUPS};

use super::fleets::groups;

#[test]
fn a_group_counts_when_it_has_a_role() {
    let mut all = [0u64; (GROUP_BYTES * GROUP_COUNT) as usize / 8];
    for own in [1, 4] {
        all[(own * GROUP_BYTES + GROUP_ASSIGNMENT) as usize / 8] = 0x7000;
    }
    let mut ship = [0u64; GROUPS / 8 + 1];
    let at = |ship: &[u64]| Address::new(ship.as_ptr().expose_provenance());
    assert_eq!(groups(at(&ship)), 0);
    ship[GROUPS / 8] = all.as_ptr().expose_provenance() as u64;
    assert_eq!(groups(at(&ship)), 0b1_0010);
}
