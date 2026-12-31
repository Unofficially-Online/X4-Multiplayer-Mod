//! Who may note since when a waiting build lacks its wares.
extern crate std;

use x4::Address;

use super::built::looks_for_wares;
use super::local;
use super::missing::{Look, holds_back, is_noting, more, moves_no_supplier, notes_nothing, slots, whose};

/// What every PC does in the same step notes it: outside, and for an owned sector in a renewal or a record.
#[test]
fn every_pc_notes_it_in_the_same_step() {
    assert_eq!(whose(false, false, || false), Look::All);
    assert_eq!(whose(true, true, || false), Look::All);
}

/// The yard's manager or a trader of an owned sector asks for a price, on its owner's PC alone.
#[test]
fn the_owners_scripts_note_nothing() {
    assert_eq!(whose(true, false, || false), Look::Own);
    assert_eq!(whose(true, false, || true), Look::Own);
}

/// A player looks at the yard.
#[test]
fn a_screen_notes_nothing() {
    assert_eq!(whose(false, false, || true), Look::Screen);
}

/// The sum tells another step, another number of wares and another order.
#[test]
fn the_sum_is_of_these_notes_in_this_order() {
    let sum = |notes: [(u64, u64); 2]| notes.into_iter().fold(0, |sum, (tick, lacks)| more(sum, tick, lacks));
    assert_eq!(sum([(1757, 2), (1997, 2)]), sum([(1757, 2), (1997, 2)]));
    assert_ne!(sum([(1757, 2), (1997, 2)]), sum([(1758, 2), (1997, 2)]));
    assert_ne!(sum([(1757, 2), (1997, 2)]), sum([(1757, 2), (1997, 1)]));
    assert_ne!(sum([(1757, 2), (1997, 2)]), sum([(1997, 2), (1757, 2)]));
}

/// X4 notes what a slot lacks while it looks for its wares (4) and while it waits for them (6), and in nothing else it does.
#[test]
fn a_slot_notes_it_only_while_it_looks_for_wares() {
    let looks: std::vec::Vec<u32> = (0..12).filter(|&state| looks_for_wares(state)).collect();
    assert_eq!(looks, [4, 6]);
}

/// The owner's look whether a slot can go on notes nothing: the next renewal does, on every PC. It does not come to what only
/// this PC knows of.
#[test]
fn the_owners_look_at_a_slot_notes_nothing() {
    assert!(notes_nothing(whose(true, false, || false), || true));
    assert!(!notes_nothing(whose(true, false, || false), || false));
    assert!(!notes_nothing(whose(true, true, || false), || true));
    assert!(!notes_nothing(whose(false, false, || false), || true));
}

/// A supply ship notes what it lacks in what all PCs do in the same step alone. Any other ship is brought up to date by its owner.
#[test]
fn one_pcs_work_moves_no_supply_ship() {
    for (is_own, is_again) in [(true, false), (false, true), (true, true)] {
        assert!(moves_no_supplier(is_own, is_again, false, || true));
        assert!(!moves_no_supplier(is_own, is_again, true, || true), "every PC renews its offers");
        assert!(!moves_no_supplier(is_own, is_again, false, || false), "another ship");
    }
    assert!(!moves_no_supplier(false, false, false, || true), "a record, or a script every PC runs");
}

/// What every PC does in a record's step as the work of the sector that told it notes nothing, neither at its owner's nor at
/// the others'; what is everybody's does.
#[test]
fn work_done_after_its_owner_notes_nothing() {
    let look = |is_everybodys: bool| whose(true, !local::passes(is_everybodys, false), || false);
    assert_eq!([false, true].map(look), [Look::Own, Look::All]);
}

/// Such work brings no station up to date on the others either, but a ship, as at its owner's, and a station whose offers are
/// renewed. In what is everybody's nothing is held.
#[test]
fn work_done_after_its_owner_moves_no_station() {
    assert!(holds_back(true, false, || true));
    assert!(!holds_back(true, false, || false), "a ship");
    assert!(!holds_back(true, true, || true), "a renewal");
    assert!(!holds_back(false, false, || true), "everybody's");
}

/// Without a session of owners nothing is noted, and X4 brings a station up to date as it always did.
#[test]
fn no_slot_notes_anything_without_owners() {
    slots(Address::NULL, 5.0, true);
    assert!(!is_noting());
}
