//! When a ship X4 made for a tunnel ends at once (`tunnel_ends`).
use x4::Address;

use super::tunnel_ends::{All, Made, Why, runtime_of, why_not};

/// THE FAULT (row 511): X4 took a ship away that one PC alone had, and it flew on until a record was round. Each thing that may give
/// another PC the ship, or a say in it, keeps the record.
#[test]
fn a_ship_one_pc_alone_has_ends_at_once() {
    let no = || false;
    assert_eq!(why_not(true, no, no, no), None);
    assert_eq!(why_not(false, no, no, no), Some(Why::Moved));
    assert_eq!(why_not(true, || true, no, no), Some(Why::Players));
    assert_eq!(why_not(true, no, || true, no), Some(Why::OnItsWay));
    assert_eq!(why_not(true, no, no, || true), Some(Why::Told));
}

/// What has just ended may be gone from memory with all it was in, and a ship without a number is none of ours.
#[test]
fn what_can_not_be_read_has_no_number() {
    assert_eq!(runtime_of(Address::NULL), 0);
    let all = All::<2>::new();
    assert!(all.of(0).is_none(), "a free place is no ship");
}

/// From its record as a new ship on another PC may have it, until one says that it has none like it.
#[test]
fn a_new_ships_record_counts_until_somebody_says_no() {
    let all = All::<2>::new();
    assert!(all.add(Made::new(7, 70, 1_000)));
    let is_told = || all.of(7).map(|own| own.get().is_told);
    assert_eq!(is_told(), Some(false));
    all.tells(7, true);
    assert_eq!(is_told(), Some(true));
    all.tells(8, false);
    all.tells(0, false); // a PC without the ship heard the no
    assert_eq!(is_told(), Some(true));
    all.tells(7, false);
    assert_eq!(is_told(), Some(false));
}

/// A ship that is not noted ends by a record: so does the oldest when there is no room, and every one of another session.
#[test]
fn without_room_the_oldest_goes_the_old_way() {
    let all = All::<2>::new();
    assert!(all.add(Made::new(7, 70, 1_000)));
    assert!(all.add(Made::new(8, 70, 1_001)));
    assert!(!all.add(Made::new(9, 70, 1_002)));
    assert_eq!([7, 8, 9].map(|ship| all.of(ship).is_some()), [false, true, true]);
    assert_eq!(all.of(9).map(|own| own.get().road), Some(70));
    all.clear();
    assert_eq!([0, 8, 9].map(|ship| all.of(ship).is_some()), [false; 3]);
}

/// Those that wait for the record of their end are counted while they are there, and then their place is free.
#[test]
fn who_waits_is_counted_until_it_is_gone() {
    let all = All::<3>::new();
    for ship in 7..=9 {
        all.add(Made::new(ship, 70, 1_000));
    }
    assert_eq!(all.waiting(|_| unreachable!("none waits")), 0);
    for ship in [7, 8] {
        let own = all.of(ship).expect("it is noted");
        own.set(Made { is_over: true, ..own.get() });
    }
    assert_eq!(all.waiting(|_| true), 2);
    assert_eq!(all.waiting(|ship| ship == 8), 1);
    assert_eq!([7, 8, 9].map(|ship| all.of(ship).is_some()), [false, true, true]);
}
