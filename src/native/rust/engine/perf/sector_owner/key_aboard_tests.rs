//! Whose key it is, and what its record says.
use super::key_aboard::{Turn, slot_of, turn};
use super::passing::names_at;
use super::records::{DOORS, KEY_ABOARD};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::slots::pilot_death::suit_entry::{Went, went};

/// It names the ship, not the player's slot, and one part does it.
#[test]
fn its_record_names_the_ship_and_has_one_door() {
    assert_eq!(names_at(KEY_ABOARD), Some(0b10));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&KEY_ABOARD)).count(), 1);
}

/// In an owned sector exactly one PC tells, the one of the player who pressed, player 1's as every other's; the rest wait. In
/// everybody's sector every PC does what X4 does.
#[test]
fn a_key_is_told_by_the_pc_of_the_one_who_pressed_it() {
    let slots = 1..=PLAYERS_MAX as u32;
    for pressed in slots.clone() {
        let turns = |is_everybodys| slots.clone().map(move |local| turn(is_everybodys, pressed, local));
        assert!(turns(true).all(|own| own == Turn::Now));
        assert_eq!(turns(false).filter(|&own| own == Turn::Tells).count(), 1);
        assert_eq!(turn(false, pressed, pressed), Turn::Tells);
        assert!(turns(false).all(|own| own != Turn::Now));
    }
}

/// Every player's slot comes back out of the record, and nothing else does.
#[test]
fn every_player_is_read_again() {
    for slot in 1..=PLAYERS_MAX as u32 {
        assert_eq!(slot_of(slot.into()), Some(slot));
    }
    assert_eq!([0, PLAYERS_MAX as u64 + 1, u64::MAX].map(slot_of), [None; 3]);
}

/// A told way aboard is done whatever this PC's X4 answers, but where X4 has no place to put the player.
#[test]
fn only_a_full_bridge_keeps_a_told_player_out() {
    assert_eq!(went(1), Went::Agreed);
    assert_eq!(went(6), Went::Crowded);
    assert!([0, 2, 3, 5].map(went).iter().all(|&own| own == Went::Otherwise));
}
