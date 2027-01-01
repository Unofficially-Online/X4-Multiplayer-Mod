use x4::Address;
use x4::data::{destructible, physics_body_record};

use super::decks::{Bodies, is_of_another_kind, lies_elsewhere};

/// A record of a body in the scene with this number.
struct Record([u64; 16]);

impl Record {
    fn of(scene: u64) -> Self {
        let mut own = [0; 16];
        own[physics_body_record::proposed::SCENE / 8] = scene;
        Self(own)
    }

    /// One that can be pushed, or not.
    fn that(is_pushed: bool) -> Self {
        let mut own = Self::of(0x20);
        own.0[physics_body_record::proposed::DYNAMIC.offset / 8] |=
            u64::from(is_pushed) << (physics_body_record::proposed::DYNAMIC.offset % 8 * 8);
        own
    }

    fn at(&self) -> Address {
        Address::new(self.0.as_ptr().expose_provenance())
    }
}

#[test]
fn a_deck_in_the_scene_its_ship_left_lies_elsewhere() {
    let (ship, deck, dock) = (Record::of(0x20), Record::of(0x10), Record::of(0x20));
    assert!(lies_elsewhere(deck.at(), [Some(ship.at()), None]));
    assert!(!lies_elsewhere(dock.at(), [Some(ship.at()), None]));
}

#[test]
fn a_dock_has_a_third_body_and_one_for_looks_from_afar_does_not_count() {
    let [first, second, third, afar] = [0x20, 0x20, 0x10, 0x30].map(Record::of);
    let mut dock = [0_u64; destructible::proposed::THIRD_BODY / 8 + 1];
    for (at, own) in (destructible::PHYSICS_RECORDS / 8..).zip([&first, &second, &third]) {
        dock[at] = own.at().value() as u64;
    }
    let dock = Address::new(dock.as_ptr().expose_provenance());
    assert_eq!(Bodies::of(first.at(), dock), Some(Bodies::Two));
    assert_eq!(Bodies::of(second.at(), dock), Some(Bodies::Two));
    assert_eq!(Bodies::of(third.at(), dock), Some(Bodies::Third));
    assert_eq!(Bodies::of(afar.at(), dock), None);
}

#[test]
fn a_deck_that_stands_in_a_ship_that_flies_is_of_another_kind() {
    let (flies, stands) = (Record::that(true), Record::that(false));
    assert!(is_of_another_kind(stands.at(), [Some(flies.at()), None]));
    assert!(is_of_another_kind(flies.at(), [Some(stands.at()), Some(flies.at())]));
    assert!(!is_of_another_kind(flies.at(), [Some(flies.at()), None]));
    assert!(!is_of_another_kind(stands.at(), [Some(stands.at()), None]));
    assert!(!is_of_another_kind(stands.at(), [None, None]));
}

#[test]
fn a_ship_without_a_body_or_a_scene_says_nothing() {
    let (bare, deck, second) = (Record::of(0), Record::of(0x10), Record::of(0x20));
    assert!(!lies_elsewhere(deck.at(), [None, None]));
    assert!(!lies_elsewhere(deck.at(), [Some(bare.at()), None]));
    assert!(lies_elsewhere(deck.at(), [None, Some(second.at())]));
    assert!(!lies_elsewhere(bare.at(), [Some(second.at()), None]));
}
