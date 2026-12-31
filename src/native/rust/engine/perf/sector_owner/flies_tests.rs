//! Tests of a sector that flies while all PCs look at it.
use super::flies::{counts, goes_flying, has_last_turns_in_flight, said, says_so, sum};
use super::near::Rule;

/// The record of a hand-over says how many objects there are, as before, and above that whether the sector flies.
#[test]
fn a_hand_over_says_that_its_sector_flies() {
    for own in [[0, 0], [7, 1], [2_250, 701], [0xffff, 0xffff]] {
        assert!(!says_so(said(own, false)) && says_so(said(own, true)));
        assert_eq!(said(own, false), own[0], "a sector that stands is told as ever");
        assert_eq!(counts(said(own, false)), [own[0] as u32, 0]);
        assert_eq!(counts(said(own, true)), own.map(|count| count as u32));
        assert_eq!(
            counts(said(own, true) | 0xffff_fffe << 32),
            own.map(|count| count as u32),
            "`missed` is above"
        );
    }
    assert_eq!(counts(said([1 << 20, 1 << 20], true)), [0xffff; 2], "more than there can be");
}

/// The last turns are read in flight by the switch's 2, or where a player is; by 1 the sector stands for them as ever.
#[test]
fn who_flies_through_the_last_turns() {
    let by = |switch: u32, is_played: bool| has_last_turns_in_flight(switch, || is_played);
    assert_eq!([0, 1, 2].map(|switch| by(switch, false)), [false, false, true]);
    assert_eq!([0, 1, 2].map(|switch| by(switch, true)), [true; 3]);
}

/// A place somebody waits to come into flies by the rule `near` alone: by `far` nobody works in a sector with a player in it.
#[test]
fn who_flies_behind_the_hand_over() {
    let by = |switch, rule, is_awaited| goes_flying(switch, Some(rule), false, || is_awaited);
    assert!(by(0, Rule::Near, true) && !by(0, Rule::Near, false) && !by(0, Rule::Far, true));
    assert!(by(1, Rule::Far, false) && by(2, Rule::Far, true));
    assert!(goes_flying(0, Some(Rule::Near), true, || false), "somebody is in it");
    assert!(!goes_flying(0, None, false, || true));
}

/// The number all PCs compare is another one when a sector or a step is another, and not when two sectors change places in
/// a step.
#[test]
fn the_sum_tells_which_sectors_moved_and_when() {
    let one = sum(0, 7, 100);
    assert_ne!(one, sum(0, 8, 100));
    assert_ne!(one, sum(0, 7, 101));
    assert_ne!(sum(one, 7, 101), one);
    assert_eq!(sum(sum(0, 7, 100), 8, 100), sum(sum(0, 8, 100), 7, 100));
}
