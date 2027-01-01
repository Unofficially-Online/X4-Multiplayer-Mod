//! Which chair is not turned.
use x4::data::animation::proposed::{TRIGGER_ACTIVATE_CHAIR, TRIGGER_DEACTIVATE_CHAIR};

use super::helm_chairs::{is_one, turns_away};

/// THE FAULT: the captain got up, and the chair turned from its desk with the player in it. That it is to face the desk may be said.
#[test]
fn a_chair_with_a_player_is_not_turned_away() {
    assert!(turns_away(TRIGGER_DEACTIVATE_CHAIR));
    assert!(!turns_away(TRIGGER_ACTIVATE_CHAIR));
}

/// A seat is the same by its connection or by its part; the chair beside it in the same room and one in another ship are not.
#[test]
fn the_players_chair_is_known_by_its_part() {
    let own = [0x10, 0x20, 0x30];
    assert!(is_one(own, own));
    assert!(is_one(own, [0x10, 0x21, 0x30]), "another connection on the same part");
    assert!(!is_one(own, [0x10, 0x21, 0x31]), "the chair beside it");
    assert!(!is_one(own, [0x11, 0x20, 0x30]), "another ship");
    assert!(!is_one([0x10, 0x20, 0], [0x10, 0x21, 0]), "two without a name are not one");
}
