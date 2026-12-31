//! Tests of what stays a player's when their sector becomes everybody's.
use super::granted::{Business, GoesOn, Hold, Step, business};

/// While a sector has its owner still, a landing there goes on at that PC alone, whoever had it before; at the others it ends.
/// At the opening one that was begun by all goes on everywhere, and one that only the owner had ends as everybody else's. So
/// does each in a sector that opens in the step it is handed over: it has not flown, so nobody but the owner has begun one.
#[test]
fn a_landing_goes_on_where_it_was_begun() {
    for (was_own, has_flown) in [(false, false), (false, true), (true, false), (true, true)] {
        for step in [Step::People, Step::HandedOver] {
            assert_eq!(business(step(true), was_own, has_flown), Business::Own);
            assert_eq!(business(step(false), was_own, has_flown), Business::Ends);
        }
    }
    assert_eq!(business(Step::Opens, false, true), Business::Everybodys);
    assert_eq!(business(Step::Opens, true, true), Business::Ends);
    assert_eq!(business(Step::Opens, false, false), Business::Ends);
    assert_eq!(business(Step::Opens, true, false), Business::Ends);
}

/// The dock each ship had is known, and a dock that nobody had is not one of theirs.
#[test]
fn the_docks_they_had_are_known() {
    let mut own = GoesOn::NOTHING;
    assert!(own.dock_of(7) == 0 && !own.is_theirs(0));
    own.had(7, 70);
    own.had(8, 0);
    assert_eq!([7, 8, 9].map(|ship| own.dock_of(ship)), [70, 0, 0]);
    assert_eq!([70, 0, 7].map(|dock| own.is_theirs(dock)), [true, false, false]);
}

/// An opening waits as long as there is something to wait for, and not for ever: behind 20 seconds of the game it opens all
/// the same, however many steps that are, and does not begin to wait anew before that thing is over.
#[test]
fn an_opening_waits_for_so_long() {
    let first = Hold::NONE.asked(500, 70.0, true);
    assert_eq!(first, Hold { from: 500, last: 500, times: [70.0; 2] });
    assert!(first.waits() && first.is_now(500) && first.is_now(501) && !first.is_now(502));
    let last = first.asked(899, 89.95, true);
    assert!(last.waits() && last.from == 500);
    let over = last.asked(900, 90.0, true);
    assert!(!over.waits() && !over.is_now(900));
    assert!(!over.asked(9_000, 495.0, true).waits());
    assert_eq!(over.asked(9_001, 495.05, false), Hold::NONE);
    assert!(over.asked(9_001, 495.05, false).asked(9_002, 495.1, true).waits());
}

/// Nothing to wait for: it does not wait, and has not.
#[test]
fn an_opening_with_nothing_under_way() {
    let own = Hold::NONE.asked(500, 70.0, false);
    assert!(own == Hold::NONE && !own.waits() && !own.is_now(500) && !own.is_now(0));
}

/// What goes on is found again, and nothing else; more than there is room for is left out.
#[test]
fn what_goes_on_is_known() {
    let mut own = GoesOn::NOTHING;
    assert!(!own.has(0));
    for runtime in 1..=500 {
        own.add(runtime);
    }
    assert!(own.has(1) && own.has(100) && !own.has(0) && !own.has(500));
}
