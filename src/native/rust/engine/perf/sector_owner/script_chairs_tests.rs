use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Cell;

use super::script_chairs::{Chair, Stands, clear, does, place};

/// X4's numbers of a chair's kind: the plain one, and another.
const PLAIN: i32 = 0x11;
const OTHER: i32 = 0x12;

const fn stands(kind: i32, is_active: bool) -> Stands {
    Stands { kind, is_active }
}

#[test]
fn a_chair_goes_from_state_to_state_as_x4_has_it() {
    let away = stands(PLAIN, false);
    assert_eq!(away.hears((OTHER, Some(true))), stands(OTHER, true));
    assert_eq!(away.hears((OTHER, None)), stands(OTHER, false));
    // one that faces its desk keeps its kind until it is turned away
    let there = stands(OTHER, true);
    assert_eq!(there.hears((PLAIN, Some(true))), there);
    assert_eq!(there.hears((PLAIN, Some(false))), stands(OTHER, false));
    assert_eq!(there.hears((PLAIN, Some(false))).hears((PLAIN, Some(true))), stands(PLAIN, true));
}

#[test]
fn somebody_leaves_and_the_chair_faces_its_desk_a_second_later() {
    // MEASURED, docks406-0582: nobody had been near on PC 2, and there the chair stayed turned away
    let own = Chair::new(0x4fa15, 7, PLAIN).told(10.0, -1.0, (PLAIN, Some(false)));
    let left = own.told(12.0, 1.0, (PLAIN, Some(true)));
    assert!(!left.at(12.9).stands.is_active);
    assert_eq!(left.at(13.0).stands, stands(PLAIN, true));
    assert_eq!(left.at(13.0).later, None);
    // somebody who comes in between turns it away, and what was said for later still comes
    let again = left.told(12.5, -1.0, (PLAIN, Some(false)));
    assert!(!again.stands.is_active && again.at(13.0).stands.is_active);
    // what is due comes before what is said now
    assert!(!left.told(14.0, -1.0, (PLAIN, Some(false))).stands.is_active);
}

#[test]
fn each_chair_has_one_place_and_those_that_are_gone_leave() {
    let all = [const { Cell::new(Chair::new(0, 0, 0)) }; 2];
    let used = AtomicUsize::new(0);
    let first = place(&all, &used, [1, 5], PLAIN).expect("room");
    first.set(first.get().told(0.0, -1.0, (PLAIN, Some(true))));
    assert!(place(&all, &used, [1, 5], OTHER).expect("the same").get().stands.is_active);
    assert!(place(&all, &used, [1, 6], OTHER).is_some());
    assert!(place(&all, &used, [2, 5], PLAIN).is_none());
    clear(&all, &used, |on| on != 1);
    assert_eq!(used.load(Relaxed), 0);
    assert_eq!(place(&all, &used, [2, 5], PLAIN).expect("room").get(), Chair::new(2, 5, PLAIN));
}

#[test]
fn what_x4_calls_the_two_actions() {
    assert_eq!([6, 0x25, 0x3b].map(does), [Some(true), Some(false), None]);
}
