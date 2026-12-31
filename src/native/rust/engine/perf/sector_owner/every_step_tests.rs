//! The calls of a step: each has its own time.
use super::every_step::Calls;

/// Each call is counted at its place, step after step, and what is behind the last one nowhere.
#[test]
fn each_call_has_its_own_time() {
    let calls = Calls::<3>::new();
    for begin in [10_000, 100_000] {
        let mut step = calls.begin_at(begin);
        [2_000, 2_000, 9_000, 50_000].into_iter().for_each(|after| step.next_at(begin + after));
    }
    assert_eq!(calls.us(), [4, 0, 14]);
}

/// A step that ends early leaves the calls behind it as they were, and a clock that goes back takes nothing away.
#[test]
fn an_early_end_counts_nothing_more() {
    let calls = Calls::<3>::new();
    let mut step = calls.begin_at(5_000);
    step.next_at(8_000);
    step.next_at(7_000);
    assert_eq!(calls.us(), [3, 0, 0]);
}

/// Who goes on at a later place leaves those between as they were.
#[test]
fn a_call_that_is_not_made_costs_nothing() {
    let calls = Calls::<4>::new();
    let mut step = calls.begin_at(0);
    step.go_to(2);
    let [first, second, ..] = calls.us();
    let now = x4::os::now_ns();
    step.next_at(now);
    step.next_at(now + 5_000);
    assert!(first > 0 && second == 0);
    assert_eq!(calls.us()[3], 5);
}

/// Which call it was may be said behind it, in any order (`turns::go`).
#[test]
fn a_call_may_be_named_behind_it() {
    let calls = Calls::<3>::new();
    let mut step = calls.begin_at(0);
    step.was(2);
    let [first, second, third] = calls.us();
    assert!(third > 0);
    assert_eq!([first, second], [0, 0]);
    step.was(0);
    assert_eq!(calls.us()[1..], [0, third]);
}
