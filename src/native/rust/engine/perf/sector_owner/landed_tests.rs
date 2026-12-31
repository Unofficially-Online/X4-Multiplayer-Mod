//! Tests of which ships stand on a dock.
use super::landed::{in_order, is_a_guest, is_at_a_pier, is_free, is_passed, lists, why};
use super::passing;
use super::records::{DOORS, LANDED};

/// The record that a player's ship has landed has one door, and what waits about the ship, or about what it hangs on, keeps
/// it in its place in the line.
#[test]
fn a_landing_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&LANDED)).count(), 1);
    assert_eq!(passing::names_at(LANDED), Some(0b11));
}

/// They come in the order of their keys, whatever order the table has them in; what has no room is counted.
#[test]
fn ships_stand_in_the_order_of_their_keys() {
    let mut to = [(0, 0); 4];
    assert_eq!(in_order([(9, 1), (3, 2), (5, 3)].into_iter(), &mut to), (3, 0));
    assert_eq!(to[..3], [(3, 2), (5, 3), (9, 1)]);
    assert_eq!(in_order((0..7).map(|own| (7 - own, own)), &mut to), (4, 3));
    assert_eq!(in_order(core::iter::empty(), &mut to), (0, 0));
}

/// A landing place is free while nobody stands on it and nobody was promised it; a store takes ships until it is full,
/// whoever was promised a place there.
#[test]
fn a_dock_is_free_by_x4s_rule() {
    let place = |many, promised| is_free(1, many, promised, false);
    assert!(place(0, false) && !place(1, false) && !place(0, true) && !place(1, true));
    let store = |many, promised| is_free(40, many, promised, true);
    assert!(store(0, true) && store(39, true) && !store(40, false));
    assert!(is_free(0, 7, false, false) && !is_free(0, 7, true, false));
}

/// The log's word tells the reasons apart, and how many ships stand on the dock.
#[test]
fn the_log_says_why_a_dock_is_not_free() {
    assert_eq!(why([true, true, false, false, false], 0), 0b11);
    assert_eq!(why([false, true, true, false, false], 0), 0b110);
    assert_eq!(why([false, true, false, true, false], 1), 0x10a);
    assert_eq!(why([false; 5], 300), 0xff00);
    assert_eq!(why([false, false, false, false, true], 0), 0b1_0000);
}

/// THE FAULT: a large ship at a pier has docks of its own, and the owner's PC knows of it before the others. It stands there when
/// it does here, and when it was told to; one told to hang in a zone does not.
#[test]
fn a_ship_at_a_pier_stands_there_by_either() {
    let dock_in = |runtime| if runtime == 0x51 { runtime } else { 0 };
    assert!(is_at_a_pier(0x51, 0, dock_in) && is_at_a_pier(0, 0x51, dock_in));
    assert!(is_at_a_pier(0x51, 0x20, dock_in));
    assert!(!is_at_a_pier(0, 0, dock_in) && !is_at_a_pier(0, 0x20, dock_in));
}

/// THE FAULT: a fighter that asks its own carrier, while that one is at a pier, would be refused every dock on it. Only a ship
/// at what is asked is a guest there, and where nobody asks to be let in none is.
#[test]
fn a_carrier_at_a_pier_lets_its_own_ships_in() {
    let [carrier, station] = [0x1000, 0x2000];
    assert!(is_a_guest(carrier, station));
    assert!(!is_a_guest(carrier, carrier) && !is_a_guest(carrier, 0));
}

/// X4 finds the ships in the sixth list, and nothing in those before it.
#[test]
fn they_are_in_the_list_x4_looks_at() {
    let own = lists(0x1000, 3);
    assert_eq!(own.len(), 6 * 4);
    assert_eq!(own[..20], [0; 20]);
    assert_eq!(own[20..], [0x1000, 0x1018, 0x1018, 3]);
    assert_eq!(lists(0x1000, 0)[20..], [0x1000, 0x1000, 0x1000, 0]);
}

/// THE FAULT: a ship starts into a zone the others have no name for yet, so its record waits in the line, and it lands on a
/// dock they know before that goes: the landing overtakes the start, and the start took the ship out of the dock again.
#[test]
fn the_later_landing_wins() {
    let last = ([0x31, 0x20, 1_010], 1_006);
    assert!(is_passed(last, 0x31, 1_000));
    assert!(!is_passed(last, 0x31, 1_006), "the same one");
    assert!(!is_passed(last, 0x31, 1_020));
    assert!(!is_passed(last, 0x32, 1_000), "another ship with the same place in the list");
    assert!(!is_passed(([0; 3], 0), 0x31, 1_000), "the first one");
}
