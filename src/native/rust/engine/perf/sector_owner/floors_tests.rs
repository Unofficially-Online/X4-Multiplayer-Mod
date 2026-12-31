//! When a ship's floor is made anew before its crew is let go.
use super::floors::{Crew, Does, SHIPS, Stage, next};
use super::underway;

/// THE FAULT, rooms63-cross, 9,087: the last of the crew was let go, and the floor stayed each PC's own. First the doors come to
/// rest, then the plans are asked for, once.
#[test]
fn the_doors_come_to_rest_before_the_floor_is_read() {
    let own = Stage::Walked;
    assert_eq!(next(own, false, true, false), Does::Waits, "somebody walks still");
    assert_eq!(next(own, true, true, false), Does::Begins);
    assert_eq!(next(Stage::Rests, true, false, true), Does::Waits, "a door moves");
    assert_eq!(next(Stage::Rests, true, false, false), Does::Asks);
    assert_eq!(next(Stage::Asked(8_920), true, false, false), Does::Waits, "once is enough");
}

/// Somebody is sent off while the others wait for the floor: it begins anew when they stand, and not before.
#[test]
fn whoever_is_sent_off_meanwhile_has_it_begin_anew() {
    for stage in [Stage::Rests, Stage::Asked(8_920)] {
        assert_ne!(next(stage, false, true, true), Does::Begins);
        assert_eq!(next(stage, true, true, false), Does::Begins);
        assert_eq!(next(stage, true, true, true), Does::Begins);
    }
}

/// Two stand for the second time, and a third is sent off, or the word about them is still to come, as a PC tells of so many a step
/// (share-audit, 01:18 and 01:27): nobody is let go before all of them stand for the second time.
#[test]
fn nobody_is_let_go_before_all_aboard_are() {
    let two = Crew::NOBODY.with(true, true).with(true, true);
    assert!(!two.with(false, false).all_go, "sent off");
    assert!(!two.with(false, true).all_go, "they stand, and were not asked once more");
    assert!(!two.with(true, false).all_go, "their word is still to come");
    assert!(two.with(true, true).all_go);
}

/// A script has put the last one who walked somewhere, and nobody is held: the floor is each PC's own all the same.
#[test]
fn a_ship_nobody_is_held_in_any_longer_is_owed_a_floor() {
    assert_eq!(next(Stage::Walked, true, false, false), Does::Begins);
    assert_eq!(next(Stage::Rests, true, false, false), Does::Asks);
}

/// Of a crew, in whatever order they are looked at: the doors come to rest when each stands or did, and one is new.
#[test]
fn one_pass_says_what_is_so_with_a_crew() {
    let says = |crew: &[(bool, bool)]| {
        crew.iter().fold(Crew::NOBODY, |all, &(again, stands)| all.with(again, stands))
    };
    let walks = (false, false);
    let new = (false, true);
    let asked = (true, false);
    for crew in [[walks, new, asked], [asked, walks, new], [new, asked, walks]] {
        assert_eq!(says(&crew), Crew { all_stand: false, some_new: true, all_go: false });
    }
    for crew in [[asked, new], [new, asked]] {
        assert_eq!(says(&crew), Crew { all_stand: true, some_new: true, all_go: false });
    }
    assert_eq!(says(&[asked, asked]), Crew { all_stand: true, some_new: false, all_go: false });
}

/// THE FAULT, shots-0583, 5,930: 76 ships had a pilot each, there was room for 32, and the other 44 were let go beside a floor that
/// is each PC's own.
#[test]
fn everybody_may_be_in_a_ship_of_their_own() {
    assert!(SHIPS >= underway::PEOPLE);
}
