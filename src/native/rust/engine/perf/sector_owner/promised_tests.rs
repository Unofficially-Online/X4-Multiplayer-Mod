//! Tests of the dock a player's ship is promised, told in the step of the promise.
use super::passing;
use super::promised::{Watched, is_fresh};
use super::records::{DOORS, PROMISED};
use super::sampled::place_of;

/// The record has one door, and what waits about its ship or its dock keeps it in its place in the line.
#[test]
fn the_record_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&PROMISED)).count(), 1);
    assert_eq!(passing::names_at(PROMISED), Some(0b101));
}

/// A new dock is told once, from the step it was promised in, however long its message has no room; and not again while the
/// record is on its way or when it is done.
#[test]
fn a_promise_is_told_once() {
    let rests = Watched { runtime: 7, ..Watched::NONE };
    assert_eq!(rests.after(100, 0, 0), rests);
    let promised = rests.after(101, 5, 0);
    assert!(promised.waits() && (promised.since, promised.dock) == (101, 5));
    assert_eq!(promised.after(102, 5, 0), promised);
    let said = Watched { said: 102, ..promised };
    assert!(!said.waits());
    assert_eq!((said.after(103, 5, 0), said.after(107, 5, 5)), (said, rests));
}

/// What changes while a record is on its way is told, too: another dock, and that there is none any longer, which is what
/// everybody still thinks. A promise that is taken back before a message could say it is nothing.
#[test]
fn the_last_word_counts() {
    let rests = Watched { runtime: 7, ..Watched::NONE };
    let said = Watched { runtime: 7, since: 101, dock: 5, said: 102 };
    for dock in [0, 6] {
        let next = said.after(104, dock, 0);
        assert_eq!(next, Watched { runtime: 7, since: 104, dock, said: 0 });
        assert!(next.waits());
    }
    assert_eq!(rests.after(101, 5, 0).after(102, 0, 0), rests);
}

/// THE FAULT: a record that stands in a long line counted as lost after 64 steps and went there once more, six times in a line
/// of 400 steps. While the line has it, it is not lost; once it has gone out it has half that time to be done.
#[test]
fn what_stands_in_the_line_is_not_told_again() {
    let said = Watched { runtime: 7, since: 101, dock: 5, said: 102 };
    assert_eq!(said.renewed(133, || true), said);
    let still = (103..500).fold(said, |own, tick| own.renewed(tick, || true).after(tick, 5, 0));
    assert!(!still.waits() && still.since == 101 && still.said > 460);
    let gone = |tick: u64| still.renewed(tick, || false).after(tick, 5, 0);
    assert!(!gone(still.said + 63).waits() && gone(still.said + 64).waits());
    // Another dock meanwhile is told all the same.
    assert!(still.renewed(500, || true).after(500, 6, 0).waits());
    let waits = Watched { said: 0, ..said };
    assert_eq!(waits.renewed(900, || true), waits);
}

/// A record that never came, or that an older turn undid, is told again.
#[test]
fn what_is_not_known_is_told_again() {
    let said = Watched { runtime: 7, since: 101, dock: 5, said: 102 };
    assert_eq!(said.after(165, 5, 0), said);
    assert!(said.after(166, 5, 0).waits());
    let rests = said.after(107, 5, 5);
    assert!(rests.after(130, 5, 0).waits());
}

/// A turn that was read before such a record does not change that ship's dock; one of another sector, or much later, does.
#[test]
fn an_older_turn_does_not_count() {
    let last = [70, 900, 1_000];
    assert!(is_fresh(last, 70, 900, 1_000) && is_fresh(last, 70, 900, 1_299));
    assert!(
        !is_fresh(last, 70, 900, 1_300) && !is_fresh(last, 70, 901, 1_001) && !is_fresh(last, 71, 900, 1_001)
    );
    assert!(!is_fresh([0; 3], 0, 0, 1));
}

/// The middle of the delays is among so many steps.
#[test]
fn delays_have_their_places() {
    let steps = [0, 20, 21, 40, 41, 640, 1_280, 1_281, 90_000];
    assert_eq!(steps.map(place_of), [0, 0, 1, 1, 2, 5, 6, 7, 7]);
}
