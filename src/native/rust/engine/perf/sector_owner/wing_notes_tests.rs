//! What names a note in the row, and that the note X4's scripts keep a wing's distance in is meant.
use x4::Address;

use super::groups::GROUP;
use super::Decides;
use super::wing_notes::{DISTANCE, GROUPS, TURN, answer, holds, number};

/// X4's scripts write it so (order.fight.escort).
#[test]
fn a_distance_is_x4s_note() {
    assert_eq!(DISTANCE, b"$squad_formationdist");
}

/// X4's scripts write whose wing docks first so (order.dock, order.fight.escort). THE FAULT (row 501): a leader in a sector of one PC's
/// took the turn at a carrier every PC works out, there alone.
#[test]
fn a_turn_to_dock_is_x4s_note() {
    assert_eq!(TURN, b"$blockingdockapproach");
    assert_eq!(number(TURN), 0xeb38_ef4b, "its number in the logs");
}

/// A turn is one only beside the ship. THE FAULT: the ship went through a gate while the holder was on its way, whose script could not
/// take the name away over the border, and the other wings waited for it. Who is gone is X4's to see.
#[test]
fn a_turn_ends_at_a_border() {
    let worlds = [Decides::Everyone, Decides::Here, Decides::Elsewhere];
    for ship in worlds {
        assert_eq!(worlds.map(|own| holds(ship, Some(own))), worlds.map(|own| own == ship));
        assert!(holds(ship, None));
    }
}

/// THE FAULT it must not make: X4 lets a ship join a new group after a yes, though only the note that nobody wrote would
/// have held it. A distance, and a note that goes, are answered as written.
#[test]
fn a_new_group_is_not_joined() {
    let answers = |kind: u32| answer(Address::new([u64::from(kind), 0].as_ptr() as usize));
    assert_eq!([0, GROUP, 0x1a, GROUP - 1].map(answers), [1, 0, 1, 1]);
}

/// Two notes of a wing have two numbers, and a name has the same one on every PC.
#[test]
fn a_note_has_its_own_number() {
    let names = [DISTANCE, GROUPS[0], GROUPS[1], b"$goattack", b"$squadorderupdated", b"$attacktarget"];
    let numbers = names.map(number);
    for (i, own) in numbers.iter().enumerate() {
        assert!(!numbers[..i].contains(own), "{own:x}");
    }
    assert_eq!(numbers, names.map(number));
}
