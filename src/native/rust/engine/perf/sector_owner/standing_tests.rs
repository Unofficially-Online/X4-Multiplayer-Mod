//! What the record of a passing standing carries, and what is not worth one.
use super::Decides::{Elsewhere, Everyone, Here};
use super::ahead::Change;
use super::lacks::{STEP, lacking};
use super::records::Numbers;
use super::standing::{LATE, MARKS, Said, Told, is_same, left_of, of_whom};

/// A standing as a hit sets it: hostile, for ten minutes, then it fades.
const HOSTILE: Said =
    Said { change: Change::Set(-1.0, 0.02, 540.0), reason: 4, is_silent: false, is_more: false };

#[test]
fn a_record_says_what_x4_was_asked() {
    let more =
        Said { change: Change::Set(0.25, 1.0, 0.0), reason: 0xffff_ffff, is_silent: true, is_more: true };
    let over = Said { change: Change::Over, reason: 0, is_silent: false, is_more: false };
    for said in [HOSTILE, more, over] {
        for who in [(0x2001, false), (0x77, true)] {
            let numbers = said.numbers(who, 0xfac, 1_200);
            assert_eq!((numbers[0], numbers[1], numbers[STEP]), (who.0, 0xfac, 1_200));
            assert_eq!(Said::of(&numbers), said);
            // Marked as one that could not be done, it still says the same.
            assert_eq!(Said::of(&lacking(&numbers)), said);
        }
    }
    // Whose key it is, is told apart.
    assert_ne!(HOSTILE.numbers((7, true), 1, 2), HOSTILE.numbers((7, false), 1, 2));
}

#[test]
fn the_same_is_not_told_with_every_hit() {
    let own = (-1.0, 0.02, 540.0);
    assert!(is_same(own, -1.0, Some((-1.0, 0.02, 513.5))));
    assert!(is_same((-3.0, 0.02, 540.0), -1.0, Some(own))); // it ends at -1
    // It would end too early, or too late, or it is short.
    assert!(!is_same((-1.0, 0.02, 500.0), -1.0, Some(own)));
    assert!(!is_same((-1.0, 0.02, 5.0), -1.0, Some((-1.0, 0.02, 3.9))));
    for other in [Some((-1.0, 0.02, 512.5)), Some((-1.0, 0.03, 540.0))] {
        assert!(!is_same(own, -1.0, other));
    }
    assert!(!is_same(own, -0.5, Some(own))); // what is thought now is what counts
}

/// An enemy as a rule who hits somebody stays one: X4 keeps no passing standing that says the same as the lasting one.
#[test]
fn what_is_so_as_a_rule_is_not_told() {
    let hostile = (-1.0, 0.02, 540.0);
    assert!(is_same(hostile, -1.0, None) && is_same((-3.0, 1.0, 1.0), -1.0, None));
    // A friend who hits somebody becomes an enemy for a while.
    assert!(!is_same(hostile, 1.0, None) && !is_same(hostile, -0.99, None));
}

#[test]
fn what_is_on_its_way_is_not_told_again() {
    let told = Told::<4>::new();
    let has = |numbers: &Numbers| told.has(numbers, |_| true);
    let first = HOSTILE.numbers((1, false), 9, 100);
    let at = |tick| HOSTILE.numbers((1, false), 9, tick);
    assert!(!has(&first));
    told.add(&first);
    assert!(has(&at(100)) && has(&at(119)) && !has(&at(120)));
    // While its record waits it is on its way, however long that is.
    assert!(told.has(&at(300), |step| step < 100) && !told.has(&at(300), |step| step <= 100));
    assert!(!has(&HOSTILE.numbers((2, false), 9, 100)) && !has(&HOSTILE.numbers((1, false), 8, 100)));
    // It ended meanwhile: the same standing is news again.
    let over = Said { change: Change::Over, reason: 0, is_silent: false, is_more: false };
    told.add(&over.numbers((1, false), 9, 101));
    assert!(!has(&at(102)));
    // What comes on top adds up.
    let more = Said { is_more: true, ..HOSTILE };
    told.add(&more.numbers((1, false), 9, 200));
    let again = |tick| told.has(&more.numbers((1, false), 9, tick), |_| false);
    assert!(again(219) && !again(220));
    // Four others since then: nobody remembers.
    told.add(&at(102));
    assert!(has(&at(103)));
    (2..6).for_each(|who| told.add(&HOSTILE.numbers((who, false), 9, 103)));
    assert!(!has(&at(104)));
}

/// What X4 sets with no script and no sector's Move running is the work of the sector the person is in, and not each PC's own. What a
/// script does, or the sector's own Move, is whose it was, and nobody asks for the sector.
#[test]
fn what_is_in_nobodys_name_is_the_work_of_the_persons_sector() {
    for theirs in [Here, Elsewhere, Everyone] {
        assert_eq!(of_whom(Some(Everyone), false, || Some(theirs)), Some(theirs));
    }
    // nobody can tell the others who it is: every PC does it, as before
    assert_eq!(of_whom(Some(Everyone), false, || None), Some(Everyone));
    for work in [None, Some(Here), Some(Elsewhere), Some(Everyone)] {
        assert_eq!(of_whom(work, true, || unreachable!()), work);
    }
    for work in [None, Some(Here), Some(Elsewhere)] {
        assert_eq!(of_whom(work, false, || unreachable!()), work);
    }
}

/// A standing X4 set at the owner when nobody else had the person is told with what is left of it. One that has begun to fade goes on
/// from where it is, at once; of one that is over nothing is told.
#[test]
fn what_is_left_is_told_later() {
    let change = |said| left_of(said).map(|own| own.change);
    assert_eq!(change(Some((-1.0, 0.02, 510.9))), Some(Change::Set(-1.0, 0.02, 510.9)));
    assert_eq!(change(Some((-0.4, 0.02, -3.0))), Some(Change::Set(-0.4, 0.02, 0.0)));
    assert_eq!(change(None), None);
}

/// The mark of such a record changes nothing else it says.
#[test]
fn a_late_record_says_the_same() {
    let said = left_of(Some((-1.0, 0.02, 510.9))).unwrap();
    let mut numbers = said.numbers((7, false), 9, 100);
    assert_eq!(numbers[MARKS] & LATE, 0);
    numbers[MARKS] |= LATE;
    assert_eq!(Said::of(&numbers), said);
    assert!(!said.is_silent && !said.is_more);
}
