//! When a dock lets go of its ship.
use super::dock_lets_go::{Held, is_apart, is_past, mark};

/// X4's own rule: it lets go beyond the distance of the ship's size, not at it, and never by a distance that is none.
#[test]
fn a_ship_is_past_beyond_the_distance_alone() {
    assert!(is_past(100.1, 10.0));
    assert!(!is_past(100.0, 10.0) && !is_past(0.0, 10.0));
    assert!(!is_past(-1.0, 10.0), "no ship");
    assert!(!is_past(f32::NAN, 10.0));
}

/// A platform on its way is told from one at rest.
#[test]
fn a_centimetre_is_a_ride() {
    let rest = [10.0, -4.0, 250.0];
    assert!(!is_apart(rest, rest) && !is_apart(rest, [10.0, -4.005, 250.0]));
    assert!(is_apart(rest, [10.0, -4.02, 250.0]) && is_apart(rest, [10.0, 20.0, 250.0]));
}

/// THE FAULT: one PC let go of a dock some steps after the others. The number made of those that let go tells it, whatever
/// the order of the docks in one step.
#[test]
fn another_step_makes_another_sum() {
    let sum =
        |all: [(u64, u64); 2]| all.iter().fold(0u64, |sum, own| sum.wrapping_add(mark(own.0, own.1, 0)));
    assert_eq!(sum([(7_620, 0x1be81), (7_620, 0x1be83)]), sum([(7_620, 0x1be83), (7_620, 0x1be81)]));
    assert_ne!(sum([(7_620, 0x1be81), (7_620, 0x1be83)]), sum([(7_632, 0x1be81), (7_620, 0x1be83)]));
    assert_ne!(mark(7_620, 0x1be81, 8), mark(7_620, 0x1be81, 0x108));
}

/// A dock that is held step after step has all of them counted; one that was let go between begins anew, and so does another.
#[test]
fn a_dock_is_held_from_its_first_step_on() {
    let own = Held::NONE.and(0x1be81, 7_607).and(0x1be81, 7_608).and(0x1be81, 7_609);
    assert_eq!((own.since, own.steps()), (7_607, 3));
    assert_eq!(own.and(0x1be81, 7_609).steps(), 3, "asked twice in one step");
    assert_eq!(own.and(0x1be81, 7_700).steps(), 1);
    assert_eq!(own.and(0x1be83, 7_610).steps(), 1);
}
