//! What names a note in the row, and that the note X4's scripts keep a wing's distance in is meant.
use x4::Address;

use super::groups::GROUP;
use super::wing_notes::{DISTANCE, GROUPS, answer, number};

/// X4's scripts write it so (order.fight.escort).
#[test]
fn a_distance_is_x4s_note() {
    assert_eq!(DISTANCE, b"$squad_formationdist");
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
