//! Which ships with a number of a PC's own cross with a record.
use super::over_border::{Border, border};

/// A drone all PCs have goes with a record, and one that is still to be told waits; nobody asks then who has it.
#[test]
fn a_drone_goes_with_a_record_once_it_is_told() {
    assert_eq!(border(false, false, false, || true, || unreachable!()), Border::Goes);
    assert_eq!(border(false, false, true, || unreachable!(), || unreachable!()), Border::Waits);
}

/// The small traffic's ships are nobody else's, whatever a turn may have said.
#[test]
fn what_one_pc_alone_has_crosses_as_ever() {
    assert_eq!(border(false, true, false, || unreachable!(), || unreachable!()), Border::AsEver);
    assert_eq!(border(false, true, true, || unreachable!(), || unreachable!()), Border::AsEver);
}

/// THE FAULT (row 137; loop3-0557b-asks, 4,597): a ship all PCs had, but no turn had told, flew from one sector of its owner's into
/// the next on his PC alone.
#[test]
fn a_ship_nobody_was_told_of_stays_until_it_is_told() {
    assert_eq!(border(false, false, false, || false, || false), Border::Untold);
    assert_eq!(border(false, false, false, || true, || unreachable!()), Border::Goes);
}

/// THE FAULT (loop3-0557x-asks, 7,018): a wreck on a tug's rope, which all PCs have, asked by itself and went over on one PC.
#[test]
fn what_hangs_on_a_rope_never_goes_by_itself() {
    for (is_traffics, is_new) in [(false, false), (false, true), (true, false)] {
        assert_eq!(border(true, is_traffics, is_new, || unreachable!(), || unreachable!()), Border::Stays);
    }
}

/// THE FAULT (row 135, read in the code): a wreck that drifts, which all PCs have, went over between two sectors of its owner on
/// his PC alone.
#[test]
fn what_no_record_can_name_stays_when_all_pcs_have_it() {
    assert_eq!(border(false, false, false, || false, || true), Border::Stays);
}
