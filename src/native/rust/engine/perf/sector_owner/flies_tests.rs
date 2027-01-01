//! Tests of a sector that flies while all PCs look at it.
use super::flies::{as_said, counts, goes_flying, has_last_turns_in_flight, said, says_so, sum, taken};
use super::near::Rule;

/// The record of a hand-over says how many objects there are, as before, and above that whether the sector flies.
#[test]
fn a_hand_over_says_that_its_sector_flies() {
    for own in [[0, 0], [7, 1], [2_250, 701], [0xffff, 0xffff]] {
        assert!(!says_so(said(own, false)) && says_so(said(own, true)));
        assert_eq!(counts(said(own, false)), own.map(|count| count as u32), "it may fly all the same");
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

/// THE FAULT (row 565, r60on-dayA-0595w12-1, 55,551): the record said that the sector stands, and a player came in before it was
/// heard. What the record went by counts, both ways; with no record, or with the switch at 0, who is in there now.
#[test]
fn what_the_record_went_by_counts() {
    for now in [false, true] {
        assert_eq!(as_said(now, None, true), now);
        for said in [false, true] {
            assert_eq!(as_said(now, Some(said), true), said);
            assert_eq!(as_said(now, Some(said), false), now, "the red game");
        }
    }
}

/// THE FAULT (row 565): with a player inside such a sector opened at once, without a look. All take the record as `flies` then, and
/// it says all the looks need; without one it stands as it was told.
#[test]
fn a_sector_that_was_to_stand_flies_with_a_player_in_it() {
    let word = said([2_250, 701], false);
    assert!(says_so(taken(word, true)) && !says_so(taken(word, false)));
    assert_eq!(taken(word, true), said([2_250, 701], true));
    let missed = word | 4 << 40;
    assert_eq!(taken(missed, true) >> 33, missed >> 33, "what stands above it is left alone");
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
