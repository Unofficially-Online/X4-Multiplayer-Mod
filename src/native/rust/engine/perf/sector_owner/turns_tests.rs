//! When a sector's turn comes, and who tells its sums.
extern crate std;
use std::vec::Vec;

use super::parts;
use super::turns::{
    Flowing, after_turn, asked_slot, flowing_from, goes_unlike, has_one_more, hurried, kind_of, leaves_solvers,
    may_read, shuts, steps_in_a_row, turns_due,
};

/// In a round every sector has one turn, spread evenly, also when their number changes; without a sector nothing is due.
#[test]
fn turns_are_spread_over_a_round() {
    let mut part = 0;
    let mut round = |sectors| (0..600).map(|_| turns_due(&mut part, sectors, 600)).collect::<Vec<_>>();
    for sectors in [1, 71, 149, 148, 0, 600] {
        let turns = round(sectors);
        assert_eq!(turns.iter().sum::<u64>(), sectors);
        assert!(turns.iter().all(|&turns| turns <= 1), "{sectors}");
    }
    assert_eq!(round(1200), [2; 600]);
    assert_eq!(turns_due(&mut 0, 5, 0), 0);
}

/// A turn that stands goes on when somebody comes in, unless its last part has gone or its sector is to be handed over.
#[test]
fn a_turn_flows_from_the_step_somebody_plays_there() {
    let reads = [0, 1, 2, 3, 4].map(|stage| flowing_from(stage, true));
    assert_eq!(reads, [None, Some(Flowing::Waits), Some(Flowing::Reads), None, None]);
    let others = [0, 1, 2, 3, 4].map(|stage| flowing_from(stage, false));
    assert_eq!(others, [None, Some(Flowing::Waits), None, None, None]);
}

/// A step reads longer while a sector is not read yet, but never too long, and as at any other time when that is less.
#[test]
fn the_first_read_may_take_more_of_a_step() {
    assert_eq!([0, 1, 2].map(may_read), [[2_500, 500]; 3]);
    assert_eq!([3, 5].map(may_read), [[3_000, 1_500], [5_000, 2_500]]);
    assert_eq!([6, 1_000, u64::MAX].map(may_read), [[5_000, 2_500]; 3]);
    let hurry = |ms| hurried(ms, may_read(5));
    assert_eq!([0, 5].map(hurry), [[5_000, 2_500]; 2]);
    assert_eq!([25, u64::MAX].map(hurry), [[25_000, 20_000], [1_000_000, 800_000]]);
}

/// How long a sector waits to be read is counted from the step it became this PC's own, each time anew, and so in the next
/// session, whose steps begin again.
#[test]
fn the_wait_for_the_first_read_is_counted_in_a_row() {
    let mut steps = [0; 2];
    let mut waits = |tick| {
        steps = steps_in_a_row(steps, tick);
        steps[1] - steps[0] + 1
    };
    assert_eq!([910, 911, 912, 1510, 1511, 3, 4].map(&mut waits), [1, 2, 3, 1, 2, 1, 2]);
}

/// The others are asked one after the other, the owner never.
#[test]
fn an_owner_asks_the_others() {
    let asked =
        |owner, there| (0..4).filter_map(|question| asked_slot(owner, question, there)).collect::<Vec<_>>();
    assert_eq!(asked(1, 0b11), [2, 2, 2, 2]);
    assert_eq!(asked(2, 0b11), [1, 1, 1, 1]);
    assert_eq!(asked(2, 0b111), [1, 3, 1, 3]);
    assert_eq!(asked(3, 0b1111), [1, 2, 4, 1]);
    // Nobody plays in slot 2 any longer.
    assert_eq!(asked(1, 0b1101), [3, 4, 3, 4]);
    assert_eq!(asked(1, 0b1), []);
}

/// A sector that is the same on the other PC is handed over; else it has a turn more, but not for ever.
#[test]
fn a_sector_has_two_turns_more_at_most() {
    assert!(!has_one_more(0, 0));
    assert!(has_one_more(3, 0) && has_one_more(1, 1) && !has_one_more(1, 2));
    // What goes after them is named, but not what only X4's pathing pass has left, nor what nobody has looked at.
    assert!(goes_unlike(Some([2, 2])) && goes_unlike(Some([9, 1])));
    assert!(!goes_unlike(Some([9, 0])) && !goes_unlike(Some([0, 0])) && !goes_unlike(None));
}

#[test]
fn a_sector_has_a_turn_before_its_people_are_told_and_a_proved_one_behind_them() {
    let [goes, hands_over, proves] = [0, 3, 4];
    for hurries in [false, true] {
        assert_eq!([after_turn(false, false, hurries), after_turn(false, true, hurries)], [goes; 2]);
        assert_eq!(
            after_turn(true, false, hurries),
            hands_over,
            "its people are told now, and their scripts end"
        );
    }
    assert_eq!(after_turn(true, true, false), proves, "nobody there does anything more");
    assert_eq!(
        after_turn(true, true, true),
        hands_over,
        "everybody loads one PC's world: nothing is to be proved"
    );
}

/// Every PC hears from the turn itself that its sector stands still from now on.
#[test]
fn the_first_of_the_last_turns_leaves_the_solvers_to_the_last() {
    assert!(leaves_solvers(true, false, false), "its people are told behind it, and then comes the last one");
    assert!(!leaves_solvers(true, true, false), "the last one, and one more behind it, tell them all");
    assert!(!leaves_solvers(false, false, false), "an ordinary turn tells what is otherwise");
    assert!(!leaves_solvers(true, false, true), "no turn comes behind the first one when all go at once");
}

#[test]
fn a_turn_before_a_hand_over_says_so() {
    assert!(!shuts(kind_of(false, false)), "an ordinary one: the ships fly on");
    assert!(shuts(kind_of(false, true)) && shuts(kind_of(true, true)));
    assert!(shuts(parts::kind_of(true)), "and so does its first part");
    let others = [super::turns::LOOSE, super::flow::GOES_ON, parts::kind_of(false)];
    assert!(!others.into_iter().any(shuts), "called off, it goes on with the next that is told");
    let kinds = [kind_of(false, false), kind_of(false, true), kind_of(true, true)];
    assert!(kinds.iter().all(|kind| !others.contains(kind)), "each goes to its own reader");
    assert!([true, false].map(parts::kind_of).into_iter().all(parts::is_followed));
    assert!(!kinds.into_iter().chain([others[0], others[1]]).any(parts::is_followed));
}
