//! What a player's own PC writes beside a menu, by the numbers alone. That every PC does what the record says the C test of
//! pilot_stock shows, and that two PCs stay alike only a game.
use super::menu_word::{keeps, on_its_way};

/// The hands stay on the controls of a ship that travels and that nobody's autopilot flies. A press of the travel key that is on
/// its way counts as done, on or off.
#[test]
fn the_hands_stay_on_a_ship_that_travels() {
    assert!(keeps(Some(0), None, true) && keeps(None, None, true));
    assert!(!keeps(Some(0), None, false));
    assert!(!keeps(Some(0x77), None, true) && !keeps(Some(0x77), Some(true), true));
    assert!(keeps(Some(0), Some(true), false));
    assert!(!keeps(Some(0), Some(false), true));
}

/// A press is on its way until every PC has done it, and then the ship says whether it travels.
#[test]
fn a_press_counts_until_it_is_done() {
    assert_eq!(on_its_way(0, true, 3, 4), None);
    assert_eq!(on_its_way(101, true, 100, 4), Some(true));
    assert_eq!(on_its_way(101, false, 104, 4), Some(false));
    assert_eq!(on_its_way(101, true, 105, 4), None);
}
