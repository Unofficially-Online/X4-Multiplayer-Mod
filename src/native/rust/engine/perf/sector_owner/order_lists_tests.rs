//! Which queues are told, and when.
extern crate std;
use super::hand_models::Flies;
use super::order_lists::{EVERY, ROUNDS, Told, all_until, is_told, next, rounds};
use super::records::{DOORS, LISTS};
use super::values::Reader;
use super::{lots, pieces};

/// A ship is told when it is seen first and whenever its queue is another one; in between the step up to which the others
/// had the same goes on. What looks otherwise and reads the same is not told again.
#[test]
fn a_queue_is_told_when_it_changes() {
    let told = Told::<64>::new();
    let look = |step: u64| told.of(7, step).expect("room");
    let at = |looks: u64| 100 + looks * EVERY;
    assert!(!look(at(0)).is_told(5, at(0)) && !look(at(0)).is_as_told([5, 50], at(0)));
    look(at(0)).went([5, 50], at(0));
    assert!(look(at(1)).is_told(5, at(1)));
    assert_eq!(look(at(1)).same(), at(1));
    // Another queue, no room on the line for two looks: it is as old as the last look at which all had the same.
    assert!(!look(at(2)).is_told(6, at(2)) && !look(at(3)).is_told(6, at(3)));
    assert_eq!(look(at(3)).same(), at(1));
    look(at(3)).went([6, 60], at(3));
    assert_eq!(look(at(3)).same(), at(3));
    assert!(look(at(4)).is_as_told([8, 60], at(4)) && look(at(4)).is_told(8, at(4)));
    // The others left it as it was, for a player ordered something: it is told again, and as old as before.
    look(at(4)).again(at(1));
    assert_eq!(look(at(4)).same(), at(1));
    assert!(!look(at(5)).is_told(8, at(5)) && !look(at(5)).is_as_told([8, 60], at(5)));
}

/// A ship that was not looked at has been in a sector of somebody else, where its orders were made anew: it begins anew. And
/// many ships have each their own place.
#[test]
fn a_ship_that_comes_back_is_told() {
    let told = Told::<64>::new();
    let ships = 1..=20;
    ships.clone().for_each(|own| told.of(own, 100).expect("room").went([own, own], 100));
    let is_told = |own: u64, step: u64| told.of(own, step).expect("room").is_told(own, step);
    assert!(ships.clone().all(|own| is_told(own, 100 + EVERY)));
    assert!(ships.clone().all(|own| !is_told(own, 101 + 2 * EVERY)));
    assert_eq!(told.of(3, 101 + 2 * EVERY).expect("room").same(), 101 + 2 * EVERY);
}

/// When something got another owner in step 100, each part of the ships comes with all it has behind that step, whether or not the
/// step's own look was over by then. Then those that are no player's come now and then again.
#[test]
fn all_ships_are_looked_up_when_an_owner_changes() {
    let all_until = all_until(100);
    let whole: std::vec::Vec<u64> =
        (101..200).filter(|&tick| rounds(tick, all_until) == 1).map(|tick| tick % EVERY).collect();
    assert_eq!(whole.len() as u64, EVERY);
    assert!((0..EVERY).all(|part| whole.contains(&part)));
    assert_eq!([rounds(1, 0), rounds(all_until, all_until)], [ROUNDS; 2]);
}

/// The ships of a record one after the other; one that ends too early is none.
#[test]
fn a_record_is_read_ship_by_ship() {
    let words = [7u32, 1, 90, 0, 5, 0, 2, 11, 12, 8, 1, 91, 0, 0, 0, 0];
    let bytes: std::vec::Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let mut from = Reader(&bytes);
    let own = next(&mut from).expect("a ship");
    assert_eq!((own.0, own.1.len()), ([1 << 32 | 7, 90, 5], 8));
    let own = next(&mut from).expect("a ship");
    assert_eq!((own.0, own.1.len()), ([1 << 32 | 8, 91, 0], 0));
    assert!(next(&mut from).is_none());
    assert!(next(&mut Reader(&bytes[..32])).is_none());
}

/// The kind has one door, names a piece, and goes with others.
#[test]
fn the_record_has_its_door() {
    let own = |door: &&super::records::Door| (door.first..=door.last).contains(&LISTS);
    assert_eq!(DOORS.iter().filter(own).count(), 1);
    assert!(pieces::has_one(LISTS) && lots::weight(LISTS).is_some());
}

/// Player 2 walks about in their own ship and its crew flies it: its orders are told. In the chair they are the player's own business, and
/// without the switch it is as before: whosever ship it is, it is left out.
#[test]
fn a_ship_its_crew_flies_is_told_whosever_it_is() {
    assert!(is_told(Flies::Crew, 2, true) && is_told(Flies::Crew, 0, true) && is_told(Flies::Crew, 0, false));
    assert!(!is_told(Flies::Player(2), 2, true) && !is_told(Flies::Player(2), 2, false));
    assert!(!is_told(Flies::Crew, 2, false), "the red game");
    assert!(is_told(Flies::Nobody, 0, true));
}
