//! What a script asks for when it changes who leads a ship, and what it hears until X4 has done it.
use x4::Address;
use x4::data::set_object_commander_action::proposed as action;

use super::leaders::{Action, Answer, Change, Opens, has_room, name_of, named, role_in, sum_of};
use super::values;

/// A ship.
const SHIP: u64 = 0x1234;
/// Another one.
const OTHER: u64 = 0x5678;
/// It follows a leader.
const LED: Answer = Answer { leader: 7, assignment: 0x1000 };
/// It follows another one.
const LED_ANEW: Answer = Answer { leader: 8, assignment: 0x2000 };
/// It follows nobody.
const ALONE: Answer = Answer { leader: 0, assignment: 0 };

/// Where `own` stands.
fn at<T>(own: &T) -> Address {
    Address::new(core::ptr::from_ref(own).expose_provenance())
}

/// The script that has changed a leader looks at once whether it has worked.
#[test]
fn the_script_hears_what_x4_will_do() {
    let own = Opens::<2>::new();
    assert!(own.is_empty());
    assert!(own.add(SHIP, LED, 10));
    assert_eq!((own.of(SHIP), own.of(OTHER)), (Some(LED), None));
    own.done(SHIP, 10);
    assert!(own.is_empty(), "now it is so");
}

/// Taken from one leader and given to the next: the last word counts, until the last record is done.
#[test]
fn two_changes_on_their_way_end_in_the_last() {
    let own = Opens::<2>::new();
    assert!(own.add(SHIP, ALONE, 10) && own.add(SHIP, LED_ANEW, 10) && own.add(OTHER, LED, 12));
    assert_eq!(own.of(SHIP), Some(LED_ANEW));
    own.done(SHIP, 10);
    assert_eq!(own.of(SHIP), Some(LED_ANEW), "it is alone here now, and will not be");
    own.done(SHIP, 10);
    assert_eq!((own.of(SHIP), own.of(OTHER)), (None, Some(LED)));
    assert!(own.add(SHIP, LED, 20) && !own.add(3, LED, 20), "two have room");
}

/// A mission has given the ship a leader meanwhile: what was on its way is void, and its record is not the one awaited when
/// the owner's script changes the ship again.
#[test]
fn what_a_mission_does_counts() {
    let own = Opens::<2>::new();
    assert!(own.add(SHIP, LED, 10));
    own.remove(SHIP);
    assert_eq!(own.of(SHIP), None);
    assert!(own.add(SHIP, LED_ANEW, 20));
    own.done(SHIP, 10);
    assert_eq!(own.of(SHIP), Some(LED_ANEW));
    own.done(SHIP, 20);
    assert!(own.is_empty());
}

/// A record says all a script said, also that it named the group 0, or none.
#[test]
fn a_change_goes_through_a_record() {
    let plain = Change {
        ship: SHIP,
        leader: OTHER,
        assignment: 9,
        group: None,
        is_heard: true,
        tick: 77,
        whose: 1 << 63,
    };
    let first = Change { assignment: 0, group: Some(0), is_heard: false, ..plain };
    let tenth = Change { group: Some(10), ..first };
    let taken = Change { ship: SHIP, is_heard: true, tick: 5, ..Change::default() };
    for own in [plain, first, tenth, taken] {
        assert_eq!(Change::of(&own.numbers()), own);
    }
}

/// X4 finds each value of the record where it looks for the script's expression.
#[test]
fn the_action_has_its_values_in_place() {
    let mut own = Action::new(true);
    own.set(action::OBJECT, 0xa, SHIP);
    own.set(action::INFORM, 1, 1);
    let words = at(&own);
    assert_eq!(words.value() % 16, 0, "X4 copies a value of 16 bytes at once");
    assert_eq!(words.offset(8).load_plain::<u32>(), 0x8f5);
    assert_eq!((words.offset(0x28).load_plain::<u32>(), words.offset(0x30).load_plain::<u64>()), (0xa, SHIP));
    assert_eq!(words.offset(0x48).load_plain::<u32>(), 0, "no assignment is named");
    assert_eq!((words.offset(0x68).load_plain::<u32>(), words.offset(0x70).load_plain::<u64>()), (1, 1));
    assert_eq!(at(&Action::new(false)).offset(8).load_plain::<u32>(), 0x82d);
}

/// A node of X4's table: three neighbours, a mark, the key, the assignment itself.
type Node = [u64; 6];

/// An assignment goes through a record by its name.
#[test]
fn an_assignment_is_found_by_its_name() {
    let (attack, defence) = (values::hash(b"attack"), values::hash(b"defence"));
    let mut left: Node = [0, 0, 0, 0, attack.min(defence), 0];
    left[5] = 1;
    let root: Node = [0, at(&left).value() as u64, 0, 0, attack.max(defence), 2];
    let anchor: Node = [0, at(&root).value() as u64, 0, 0, 0, 0];
    for name in [attack, defence] {
        let own = named(at(&anchor), name).expect("it is there");
        assert_eq!(own.load_plain::<u64>(), if name == root[4] { 2 } else { 1 });
        assert_eq!(name_of(own), name);
    }
    assert!(named(at(&anchor), values::hash(b"trade")).is_none());
    assert_eq!(name_of(Address::NULL), 0);
}

/// The assignment of a group stands in the leader's groups; group 0 is none, and a leader may have no groups yet.
#[test]
fn a_group_has_an_assignment() {
    let mut groups = [0u64; 11 * 0x50 / 8];
    groups[3 * 10 + 1] = 0xabc0;
    let mut leader = [0u64; 0x460 / 8];
    assert!(role_in(at(&leader), 3).is_null());
    leader[0x458 / 8] = at(&groups).value() as u64;
    assert_eq!(role_in(at(&leader), 3).value(), 0xabc0);
    assert!(role_in(at(&leader), 0).is_null() && role_in(at(&leader), 4).is_null());
    assert!(role_in(at(&leader), 11).is_null(), "a script may name any number");
}

/// Two PCs have one number for a ship only when it has the same leader, the same role and the same roles in its groups.
#[test]
fn a_ship_and_its_wing_have_one_number() {
    let own = sum_of(0x31, 0x32, 1, [0, 7, 0].into_iter());
    assert_eq!(own, sum_of(0x31, 0x32, 1, [0, 7, 0].into_iter()));
    for other in [
        sum_of(0x33, 0x32, 1, [0, 7, 0].into_iter()),
        sum_of(0x31, 0, 1, [0, 7, 0].into_iter()),
        sum_of(0x31, 0x32, 0, [0, 7, 0].into_iter()),
        sum_of(0x31, 0x32, 1, [0, 0, 0].into_iter()),
        sum_of(0x31, 0x32, 1, [7, 0, 0].into_iter()),
    ] {
        assert_ne!(own, other);
    }
}

/// A leader whose groups all have other assignments takes nobody for a new one: X4 does nothing then, and so do we.
#[test]
fn a_leader_may_have_no_group_left() {
    let (attack, defence) = (Address::new(0x100), Address::new(0x200));
    let mut leader = [0u64; 0x460 / 8];
    assert!(has_room(at(&leader), attack), "it has no groups yet");
    let mut groups = [0u64; 11 * 0x50 / 8];
    (1..11).for_each(|group| groups[group * 10 + 1] = defence.value() as u64);
    leader[0x458 / 8] = at(&groups).value() as u64;
    assert!(has_room(at(&leader), defence) && !has_room(at(&leader), attack));
    assert!(has_room(at(&leader), Address::NULL), "without an assignment it needs no group");
    groups[10 * 10 + 1] = 0;
    leader[0x458 / 8] = at(&groups).value() as u64;
    assert!(has_room(at(&leader), attack));
}

/// THE FAULT: a ship made while its sector had an owner has no number all PCs share, so it was taken for one only this PC has
/// and got its leader here alone. Whom a change is about says the name every PC knows, and so does the answer meanwhile.
#[test]
fn a_ship_made_under_an_owner_is_told() {
    let own = include_str!("leaders.rs");
    assert!(own.contains("let key = name_at(ship);") && own.contains("Some(leader_key) = name_at(leader)"));
    assert!(
        own.contains(".and_then(leave::key_told)")
            && own.contains("leave::key_by_all).and_then(|key| ON_ITS_WAY")
    );
}
