//! What goes away in a sector with an owner (`leave`).
extern crate std;

use std::vec::Vec;

use x4::Address;
use x4::data::component;

use super::leave::{
    Aside, has_all_by_number, is_put_away, is_taken_by_x4, is_told_drone, or_drone, says_all_have,
};

/// What X4 asks for on another thread is taken out once, by the next message; what has no room is X4's to do.
#[test]
fn a_death_from_another_thread_waits_once() {
    let aside: Aside<3> = Aside::new();
    let taken = || {
        let mut all = Vec::new();
        aside.each(|runtime, reason| all.push((runtime, reason)));
        all
    };
    assert!(taken().is_empty());
    assert!(aside.put(0x70, 13) && aside.put(0x71, 14));
    assert!(aside.put(0x70, 13), "X4 asked twice for the same one");
    assert_eq!(taken(), [(0x70, 13), (0x71, 14)]);
    assert!(taken().is_empty());

    assert!(aside.put(0x72, 13) && aside.put(0x73, 13) && aside.put(0x74, 13));
    assert!(!aside.put(0x75, 13), "a fourth has no room");
    aside.clear();
    assert!(taken().is_empty());
}

/// A drone is put away by the ship it lies in, for X4's own reason, and by nobody else.
#[test]
fn a_ship_puts_its_drone_away() {
    const PARENT: usize = component::PARENT.offset / size_of::<usize>();
    let hangs_on = |own: Option<&[usize; PARENT + 1]>| {
        let mut object = [0; PARENT + 1];
        object[PARENT] = own.map_or(0, |own| own.as_ptr().expose_provenance());
        object
    };
    let at = |own: &[usize; PARENT + 1]| Address::new(own.as_ptr().expose_provenance());
    let zone = hangs_on(None);
    let miner = hangs_on(Some(&zone));
    let bay = hangs_on(Some(&miner));
    let [lies, flies] = [&bay, &zone].map(|own| hangs_on(Some(own)));

    assert!(is_put_away(at(&lies), 1, at(&miner)));
    assert!(!is_put_away(at(&lies), 13, at(&miner)), "a script took it away");
    assert!(!is_put_away(at(&lies), 1, Address::NULL));
    assert!(!is_put_away(at(&flies), 1, at(&miner)), "it is out");
    assert!(!is_put_away(at(&miner), 1, at(&miner)), "nobody lies in themselves");
}

/// What X4 takes away by itself waits for its owner's word. What somebody shot down, what goes off, and what we end ourselves, on
/// every PC in one step, does not.
#[test]
fn what_x4_takes_away_by_itself_is_its_owners_to_tell() {
    assert!(is_taken_by_x4(13, false, false));
    assert!(!is_taken_by_x4(13, true, false), "somebody did it");
    assert!(!is_taken_by_x4(13, false, true), "a hand-over ends the traffic's ships on every PC");
    for other in [1, 5, 12, 14] {
        assert!(!is_taken_by_x4(other, false, false), "{other} is another end");
    }
}

/// A drone sent out under an owner has a number of each PC's own, so the name all things go by is missing: it goes by the key its
/// owner told. What nobody has heard of yet, or is no ship, stays without a name; nobody is asked about what has one.
#[test]
fn a_drone_is_named_where_its_sector_changes_hands() {
    assert_eq!(or_drone(Some(5), || unreachable!(), || unreachable!()), Some(5));
    assert_eq!(or_drone(None, || true, || Some(7)), Some(7));
    assert_eq!(or_drone(None, || true, || None), None);
    assert_eq!(or_drone(None, || false, || unreachable!()), None);
}

/// near18-meet, step 1,533: the owner's PC alone has a police ship of the small traffic. It is told to nobody; a drone is, once
/// its record is on its way; what is no ship is neither.
#[test]
fn the_small_traffics_police_is_no_drone() {
    assert!(is_told_drone(true, false, || false));
    assert!(!is_told_drone(true, false, || true));
    assert!(!is_told_drone(true, true, || false));
    assert!(!is_told_drone(false, false, || false));
}

/// THE FAULT (shipped69, steps 1,638 and 2,039): two ships all PCs had made in the same steps died before their sector's first turn,
/// and the record did not say that all have them.
#[test]
fn what_has_a_number_all_share_is_had_by_all_before_any_turn() {
    let by_number = has_all_by_number(false, || false);
    assert!(says_all_have(None, by_number, false));
    assert!(says_all_have(None, by_number, true));
}

/// A rock made in a step all PCs did goes back into its field where nobody is near: for it the turns' word counts, as for what
/// was made under an owner.
#[test]
fn a_rock_with_a_number_all_share_may_be_missing_on_one() {
    let by_number = has_all_by_number(false, || true);
    assert!(!says_all_have(None, by_number, false));
    assert!(says_all_have(None, by_number, true));
}

/// Of what was made under an owner the turns say it, and of a rock its field does.
#[test]
fn what_was_made_under_an_owner_waits_for_a_turn() {
    let by_number = has_all_by_number(true, || unreachable!());
    assert!(!says_all_have(None, by_number, false));
    assert!(says_all_have(None, by_number, true));
    for (by_number, others_have) in [(false, false), (false, true), (true, false), (true, true)] {
        assert!(!says_all_have(Some(false), by_number, others_have));
        assert!(says_all_have(Some(true), by_number, others_have));
    }
}
