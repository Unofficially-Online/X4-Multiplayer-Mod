//! The real ships of the mass traffic (`craft`).
use x4::Address;

use super::craft;

/// X4's list of what is to have a real ship, in a traffic: it forgets the ships that are gone, but not what X4 took for lost.
#[test]
fn a_traffic_forgets_ships_that_are_gone() {
    let mut nodes = [[0_usize; 10]; 3];
    let mut traffic = [0_usize; 0x2c0 / 8];
    let [low, own, high] = nodes.each_ref().map(|node| node.as_ptr() as usize);
    let end = traffic.as_ptr() as usize + 0x290;
    // Each with its parent, what is left and right of it, and its ship: the last one was lost before.
    for (node, [parent, left, right, ship]) in
        nodes.iter_mut().zip([[own, 0, 0, 71], [end, low, high, 72], [own, 0, 0, 73]])
    {
        (node[0], node[1], node[2], node[9]) = (parent, left, right, ship);
    }
    nodes[2][0x38 / 8] = 1;
    (traffic[0x290 / 8], traffic[0x298 / 8], traffic[0x2b0 / 8]) = (end, own, low);
    let at = Address::new(end - 0x290);
    assert_eq!(craft::forgets(at, |_| false), 0);
    assert_eq!(craft::forgets(at, |runtime| runtime > 71), 1);
    assert_eq!(craft::forgets(at, |runtime| runtime > 71), 0);
    let ships = [low, own, high].map(|node| Address::new(node + 0x48).load_plain::<usize>());
    assert_eq!(ships, [71, 0, 73]);
}

/// From its hand-over on a sector has none of these ships, and no other sector is meant by that. Whether a zone's traffic is off
/// goes by the step number, which the library has from C: no test can ask for it.
#[test]
fn a_sector_that_was_handed_over_has_no_traffic() {
    craft::forget();
    craft::handed(5, &[]);
    assert_eq!([4, 5, 6].map(craft::rests), [false, true, false]);
    craft::forget();
    assert!(!craft::rests(5));
}
