//! Who has done a change that another PC could not do knows it.
use x4::Address;
use x4::data::component;
use x4::data::component_lifecycle::proposed::DEAD;

use super::claims;
use super::lacks::{Did, beyond, ended, is_lacking, is_refused, lacking, lacking_of, stops, what};
use super::leaders::Change;
use super::records::Numbers;

/// The last ones count, each by what it changed and by the step it was told in.
#[test]
fn a_change_is_remembered_for_a_while() {
    let own = Did::<2>::new();
    assert!(!own.has(0, 0), "nothing is no change");
    own.add(7, 100);
    assert!(own.has(7, 100) && !own.has(7, 101) && !own.has(8, 100));
    own.add(7, 101);
    own.add(8, 101);
    assert!(!own.has(7, 100) && own.has(7, 101) && own.has(8, 101));
    own.clear();
    assert!(!own.has(8, 101));
}

/// A change to what X4 has ended is not remembered: who has lost the thing already lacks nothing.
#[test]
fn a_change_to_what_has_ended_is_no_change() {
    let own = Did::<4>::new();
    let mut thing = [0u64; component::LIFECYCLE / 8 + 1];
    let at = Address::new(thing.as_mut_ptr() as usize);
    own.add_to(7, 100, at);
    assert!(own.has(7, 100), "it lives");
    let before = ended();
    at.offset(component::LIFECYCLE).store_plain::<u8>(DEAD as u8);
    own.add_to(8, 100, at);
    assert!(!own.has(8, 100) && ended() > before);
}

/// A lost change never stops a player's session; a test's stops at the first one beyond those it lets be lost.
#[test]
fn only_a_test_stops_behind_lost_changes() {
    assert_eq!([0, 1, 3, 1 << 40].map(stops), [0; 4], "nobody asked for a stop");
    assert_eq!([0, 1, 3].map(|lost| beyond(lost, 0)), [0, 1, 3]);
    assert_eq!([0, 1, 3, 4].map(|lost| beyond(lost, 3)), [0, 0, 0, 4]);
}

/// Two changes of one ship, told in one step, are two, also when two PCs tell the same: who has done one of them and lacks
/// the other lost nothing.
#[test]
fn a_change_is_known_by_who_told_it_and_all_it_says() {
    let told = [7, 0xf1, 3, 4, 5, 0, 0, 100];
    let own = Did::<4>::new();
    own.add(what(2, &told), 100);
    let lacks = |whose, numbers: &Numbers| own.has(what(3 - whose, &lacking_of(whose, numbers)), 100);
    assert!(lacks(2, &told) && !lacks(1, &told), "slot 1 told the same");
    assert!(!is_refused(&lacking_of(2, &told)));
    for at in [0, 1, 2, 3, 4, 5, 7] {
        let mut other = told;
        other[at] += 1;
        assert!(!lacks(2, &other), "number {at}");
    }
}

/// A record that says a change could not be done names the same change, and is none itself.
#[test]
fn what_was_not_done_is_named_as_it_was_told() {
    let change =
        Change { ship: 7, leader: 8, assignment: 9, group: Some(3), is_heard: true, tick: 100, whose: 5 };
    let told = change.numbers();
    assert!(!is_lacking(&told) && is_lacking(&lacking(&told)));
    assert_eq!(Change::of(&lacking(&told)), change);
    let claim = claims::numbers(7, true, false, claims::Mark { is_free: false, is_claimed: true }, 100);
    assert!(!is_lacking(&claim) && lacking(&claim)[..6] == claim[..6]);
}
