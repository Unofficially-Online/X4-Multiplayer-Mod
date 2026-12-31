//! Whose end every PC's scripts hear of at once. X4's own part runs in the game only.
use super::script_ends::{Came, came, is_by_work, is_for_all};
use super::wreck_ends::Asked;

/// THE FAULT: a mission script ended a person in a sector with an owner, and the scripts heard of it with the turn.
#[test]
fn an_end_by_a_mission_script_is_everybodys() {
    for in_sector in [false, true] {
        assert!(is_for_all(true, false, in_sector));
    }
    for (above, aboard, is_person) in [(true, true, true), (true, false, false), (false, false, true)] {
        assert_eq!(came(true, above, aboard, is_person, true), Came::Alike);
    }
}

/// So is one in the work of a record, but none that comes of another PC's turn being written, or of X4 itself.
#[test]
fn an_end_is_a_records_but_no_turns() {
    assert!(is_for_all(false, true, false));
    assert!(!is_for_all(false, true, true));
    assert!(!is_for_all(false, false, false));
}

/// A room goes with what it hangs on, on every PC; a person in it need not be in it everywhere.
#[test]
fn a_person_does_not_go_with_the_room_for_all() {
    assert_eq!(came(false, true, false, false, true), Came::Alike);
    assert_eq!(came(false, true, false, true, true), Came::Beside);
}

/// THE FAULT'S REST: a ship's end was heard at once, its pilot's with the turn, though both went in one call on every PC.
#[test]
fn a_pilot_goes_with_the_ship_for_all() {
    for (above, is_person) in [(false, true), (true, true), (false, false)] {
        assert_eq!(came(false, above, true, is_person, true), Came::Aboard);
    }
}

/// THE FAULT (ten-0571-01-far): a yard took a ship apart in the work of a record, and its pilot's end went to the scripts with the turn.
#[test]
fn a_ship_that_ends_in_a_records_work_takes_its_pilot_along() {
    assert!(is_by_work(false, true, false));
    assert!(!is_by_work(true, true, false)); // the record of its death says itself who has it
    assert!(!is_by_work(false, true, true));
    assert!(!is_by_work(false, false, false));
    let ships = Asked::<2>::new();
    ships.add(7, 23_678);
    assert!(ships.has(7, 23_678) && ships.has(7, 23_679));
    assert!(!ships.has(7, 23_677) && !ships.has(8, 23_678) && !ships.has(7, 23_690));
}

/// What only this PC has no other can hear of, however it went.
#[test]
fn nobody_hears_of_the_end_of_what_one_pc_has() {
    for (itself, aboard, is_person) in
        [(true, false, true), (true, true, false), (false, true, true), (false, false, false)]
    {
        assert_eq!(came(itself, true, aboard, is_person, false), Came::Alone);
    }
    assert_eq!(came(false, false, false, true, true), Came::Alone);
}
