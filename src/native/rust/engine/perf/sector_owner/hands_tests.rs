//! A ship that changes hands between the word of its owner's script and the record.
extern crate std;
use std::{vec, vec::Vec};

use x4::Address;
use x4::data::{object, std_string, ware};

use super::doings::{ACTS, COVER, OWNER};
use super::hands::{OnTheWay, ROOM, Takes, is_same, owner_of};
use super::leave::{by_whom, names_owner, of_owner};
use super::records::{BEGIN, DEATH, DOING, DOORS, DROPPED, GIVEN, LEADER, MELTED, OfWhom, PURSE};
use super::values::hash;

/// Memory for one object of X4's.
struct Thing(Vec<u64>);

impl Thing {
    /// All 0.
    fn new() -> Self {
        Self(vec![0; 0x200])
    }

    /// Where it is.
    fn at(&mut self) -> Address {
        Address::new(self.0.as_mut_ptr().expose_provenance())
    }

    /// A faction that is called `name`, of 15 letters at most.
    fn faction(name: &[u8]) -> Self {
        let mut own = Self::new();
        let text = own.at().offset(ware::ID);
        for (i, &letter) in name.iter().enumerate() {
            text.offset(i).store_plain::<u8>(letter);
        }
        text.offset(std_string::SIZE).store_plain::<usize>(name.len());
        text.offset(std_string::CAPACITY).store_plain::<usize>(15);
        own
    }
}

/// A scout's script turns pirate, and before that record comes a player claims the ship: it stays the player's. What nobody
/// claimed goes on.
#[test]
fn a_ship_a_player_claimed_stays_the_players() {
    let [mut teladi, mut pirates, mut player] =
        [&b"teladi"[..], b"scaleplate", b"player"].map(Thing::faction);
    let mut ship = Thing::new();
    let ship = ship.at();
    let belongs = |to: Address| ship.offset(object::TRUE_OWNER).store_plain::<Address>(to);
    assert_eq!(owner_of(ship), 0);
    belongs(teladi.at());
    let told = owner_of(ship);
    assert_eq!(told, hash(b"teladi"));
    assert!(is_same(told, owner_of(ship)), "nobody came in between: the record is done");
    belongs(player.at());
    assert!(!is_same(told, owner_of(ship)), "the record is not done");
    // Given up by its crew, it is nobody's to blow up either.
    belongs(Address::NULL);
    assert!(!is_same(told, owner_of(ship)));
    belongs(pirates.at());
    assert!(!is_same(told, owner_of(ship)));
    // Nobody could say whose it was: as ever.
    assert!(is_same(0, owner_of(ship)));
}

/// The scout's script goes on as a pirate's while its first word is still on its way: what it tells next is the pirate's.
#[test]
fn what_is_told_behind_a_change_is_the_new_owners() {
    let [police, pirates, others] = [&b"teladi"[..], b"scaleplate", b"argon"].map(hash);
    let own = OnTheWay::new();
    assert_eq!(own.of(7, police), None);
    own.add(7, police, pirates);
    own.add(8, police, others);
    assert_eq!([7, 8, 9].map(|ship| own.of(ship, police)), [Some(pirates), Some(others), None]);
    // A second change of the same ship: the last one counts, before and after the record of the first.
    own.add(7, pirates, others);
    assert_eq!(own.of(7, police), Some(others));
    own.done(7);
    assert_eq!(own.of(7, pirates), Some(others));
    own.done(7);
    assert_eq!(([7, 8].map(|ship| own.of(ship, police)), own.of(7, others)), ([None, Some(others)], None));
    own.done(9);
    assert_eq!(own.of(8, police), Some(others));
}

/// A player claims the scout while its change is on its way: that will not be done, so who sits there now speaks for the
/// player's ship, and so does it stay when the pirate had told a second change. When nobody could say whose it was, the
/// change counts for whoever has it.
#[test]
fn a_change_from_somebody_else_is_no_answer() {
    let [police, pirates, others, player] = [&b"teladi"[..], b"scaleplate", b"argon", b"player"].map(hash);
    let own = OnTheWay::new();
    own.add(7, police, pirates);
    assert_eq!(own.of(7, player), None);
    own.add(7, pirates, others);
    assert_eq!([police, pirates, player].map(|now| own.of(7, now)), [Some(others), Some(others), None]);
    own.add(8, 0, pirates);
    assert_eq!([police, player, pirates].map(|now| own.of(8, now)), [Some(pirates), Some(pirates), None]);
}

/// With no room the oldest goes, and the rest stay as they were.
#[test]
fn the_oldest_change_makes_room() {
    let own = OnTheWay::new();
    let ships = || 1..=ROOM as u64;
    ships().for_each(|ship| own.add(ship, 5, ship + 100));
    assert!(ships().all(|ship| own.of(ship, 5) == Some(ship + 100)));
    own.add(500, 5, 600);
    assert_eq!([1, 2, 500].map(|ship| own.of(ship, 5)), [None, Some(102), Some(600)]);
}

/// A death a script asked for says whose it was in the killer's place; one by a shot names the killer.
#[test]
fn a_death_says_who_killed_or_whose_it_was() {
    let shot = [7, 0x2001, 3, 1_200, 1, 0, 9, 0];
    assert_eq!((by_whom(&shot), names_owner(&shot)), ((0x2001, 3, 0), false));
    let taken = [7, 0, 0xd, 1_200, 1, 0, 9, 0];
    assert_eq!(of_owner(taken, 0), taken);
    for whose in [1, u64::MAX, hash(b"player")] {
        let own = of_owner(taken, whose);
        assert_eq!((by_whom(&own), names_owner(&own)), ((0, 0xd, whose), true));
        assert_eq!((own[0], &own[3..]), (7, &taken[3..]));
    }
}

/// Which kinds ask whose a ship is. Another one belongs here only when it says whose the ship was.
#[test]
fn the_kinds_that_take_something_ask() {
    let of = |whom: OfWhom| DOORS.iter().filter(move |door| door.of_whom == whom).map(|door| door.first);
    let mut asks: Vec<u8> = of(OfWhom::Asks).collect();
    asks.sort_unstable();
    let mut all = [DEATH, LEADER, BEGIN, GIVEN, DOING, DROPPED, PURSE];
    all.sort_unstable();
    assert_eq!(asks, all);
    assert!(of(OfWhom::Deals).any(|kind| kind == MELTED));
}

/// Whose the ship was stands behind the places of an action, where none of them takes four.
#[test]
fn an_action_that_takes_has_room_for_whose_it_was() {
    let mut takes = ACTS.iter().filter(|act| act.takes.is_some());
    assert!(takes.all(|act| act.places.len() < 4));
    let of = |number| ACTS.iter().find(|act| act.number == number).and_then(|act| act.takes);
    assert_eq!([OWNER, COVER, 0x7cb, 0x7cf].map(of), {
        [Takes::Owner, Takes::Owner, Takes::Out, Takes::Out].map(Some)
    });
    assert_eq!(of(0x680), None);
}
