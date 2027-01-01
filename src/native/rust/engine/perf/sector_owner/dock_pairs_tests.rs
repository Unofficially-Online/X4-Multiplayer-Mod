//! Tests of who lies in a dock and does not pass through what it belongs to.
use x4::Cell;

use super::dock_pairs::{Docked, Why, mark};

/// THE FAULT: 9824a lay in a dock of the station 97d43 on both PCs, and at the owner X4's list had the pair no more. What is not
/// marked is put in again. X4 has the lower number of a pair first, and of a runtime ID its low 25 bits alone.
#[test]
fn a_docked_ship_without_its_pair_is_found() {
    let ship = |ship, of| Cell::new(Docked { ship, of, ..Docked::default() });
    let all =
        [ship(0x9824a, 0x97d43), ship(0x0400_0000_0009_8053, 0x97d43), ship(0x97c1b, 0x0200_0000_0009_8ae1)];
    for pair in [[0x97d43, 0x98053], [0x97c1b, 0x98ae1], [0x97d43, 0x98ae1], [0x1, 0x9824a]] {
        mark(&all, pair);
    }
    assert_eq!(all.each_ref().map(|own| own.get().passes), [false, true, true]);
    mark(&all, [0x97d43, 0x9824a]);
    assert!(all[0].get().passes);
}

/// THE FAULT (row 575): three drones came home to two freighters, and at their owner alone X4 let them pass through these. Two of one
/// ship are two pairs, and a docked ship's pair with the same freighter is no drone's.
#[test]
fn a_drone_that_comes_home_without_its_pair_is_found() {
    let drone = |ship, of| Cell::new(Docked { ship, of, passes: false, why: Why::Home });
    let all = [drone(0x1eff65e, 0x944), drone(0x1eff700, 0x944), drone(0x1eff800, 0xafc)];
    for pair in [[0x944, 0x1eff700], [0x944, 0x0009_9999], [0xafc, 0x944]] {
        mark(&all, pair);
    }
    assert_eq!(all.each_ref().map(|own| own.get().passes), [false, true, false]);
    assert!(all.iter().all(|own| own.get().why == Why::Home));
}
