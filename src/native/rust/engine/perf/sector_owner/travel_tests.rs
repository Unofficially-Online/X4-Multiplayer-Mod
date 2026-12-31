//! Tests of owners that change while the players travel.
extern crate std;

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::vec::Vec;

use super::near::Due;
use super::plan::{NAMED_MAX, Named, Plan};
use super::sums::{AT_ONCE, LOOKED, Soon, due};
use super::travel::{
    Found, PILOT, STAYS, Test, deal, found_free, free_since, go_behind, is_near, is_ripe, is_theirs_to_begin,
    is_too_late, longest_gap, next_to_leave, tests,
};

/// Four clusters in a row, the second with two sectors: the sectors 1, 2 and 3, 4, 5.
fn far() -> Plan {
    let plan = Plan::new();
    plan.take(b"far@700").expect("the rule");
    let named = |key, slot, cluster| Named { key, slot, cluster, objects: 10 * key };
    assert!(plan.fill(&[
        named(1, 0, 11),
        named(2, 0, 12),
        named(3, 0, 12),
        named(4, 1, 13),
        named(5, 2, 14)
    ]));
    plan
}

/// Of the sectors that are to be handed over the one a player is in goes first, then those of its cluster, then the others
/// by their places.
#[test]
fn a_sector_with_a_player_is_handed_over_first() {
    let mut to_leave = [false, true, true, true, true];
    let rank = |place: usize| [2, 2, 2, 1, 0][place];
    let mut order = Vec::new();
    while let Some(place) = next_to_leave(&to_leave, rank) {
        to_leave[place] = false;
        order.push(place);
    }
    assert_eq!(order, [4, 3, 1, 2]);
}

/// The lists of the sectors that are handed over lie one beside the other, and a new one gets the longest part that is free.
#[test]
fn a_list_goes_where_most_is_free() {
    let gap = |taken: &[[usize; 2]]| longest_gap(taken.iter().copied(), 100);
    assert_eq!(gap(&[]), [0, 100]);
    assert_eq!(gap(&[[0, 30]]), [30, 100]);
    assert_eq!(gap(&[[60, 90], [0, 10]]), [10, 60], "in no order");
    assert_eq!(gap(&[[0, 40], [40, 80], [90, 100]]), [80, 90]);
    let [from, to] = gap(&[[0, 60], [60, 100]]);
    assert_eq!(from, to, "none is free");
    // One after the other, none in another's part.
    let mut taken = Vec::new();
    for count in [30, 5, 25, 40] {
        let [from, to] = longest_gap(taken.iter().copied(), 100);
        assert!(to - from >= count);
        taken.push([from, from + count]);
    }
    assert_eq!(taken, [[0, 30], [30, 35], [35, 60], [60, 100]]);
}

/// Nobody who waits for a sector waits for what was told before its list, twice: its people go right behind its first turn. A
/// sector that stands is written into its owner's world, too, a resync tells one world, and the last turn has what the ends
/// of the scripts have told: these wait.
#[test]
fn people_go_right_behind_a_turn_in_flight() {
    assert!(go_behind(true, true, false));
    assert!(!go_behind(true, false, false), "it stands");
    assert!(!go_behind(true, true, true), "a resync");
    assert!(!go_behind(false, true, false), "its last turn");
}

/// The rule names every sector, those of nobody too, and an owner that changes changes neither the plan's number nor what
/// the step check leaves out.
#[test]
fn a_hand_over_of_a_resync_that_was_called_off_is_none() {
    assert!(is_too_late(1, false));
    // While it goes on; and an ordinary one, whether or not a resync has begun since.
    assert!(!is_too_late(1, true) && !is_too_late(0, false) && !is_too_late(0, true));
}

#[test]
fn an_owner_changes_and_the_plan_stays() {
    let plan = far();
    assert!(plan.is_far() && !plan.waits());
    let owner = |key| plan.owner_of(key, |_| false);
    assert_eq!([1, 2, 3, 4, 5, 6].map(owner), [0, 0, 0, 1, 2, 0]);
    assert_eq!([1, 4, 6, 0].map(|key| plan.was_owned(key)), [false, true, false, false]);
    assert_eq!((plan.load_of(0), plan.load_of(1), plan.load_of(2)), (60, 40, 50));
    let sum = plan.sum();
    plan.give(3, 0);
    plan.give(0, 2);
    assert_eq!([1, 4].map(owner), [2, 0]);
    assert_eq!([1, 4].map(|key| plan.was_owned(key)), [true, true]);
    assert_eq!((plan.load_of(1), plan.load_of(2), plan.sum()), (0, 60, sum));
    plan.take(b"5:2").expect("a list");
    assert!(!plan.is_far() && !plan.was_owned(1));
}

/// A free cluster goes to the player whose sectors hold the least, of two the one with the lower slot; one who left, or has
/// not come yet, gets none; and whoever is alone there gets it anyway.
#[test]
fn a_free_cluster_goes_to_whom_has_least() {
    let plan = far();
    let mut loads = [0; 8];
    (1..).zip(&mut loads).for_each(|(slot, load)| *load = plan.load_of(slot));
    assert_eq!(loads, [40, 50, 0, 0, 0, 0, 0, 0]);
    assert_eq!([0b11, 0b10, 0, 0b1110].map(|there| deal(&mut loads.clone(), there, 0, 1)), [1, 2, 0, 3]);
    assert_eq!([1, 2].map(|alone| deal(&mut loads.clone(), 0b11, alone, 1)), [1, 2]);
}

/// All that wait are dealt out at one time, so every PC finds its own at once and none waits for another to take its turn.
#[test]
fn all_free_clusters_are_dealt_at_one_time() {
    let mut loads = [0; 8];
    let mut to = |objects| deal(&mut loads, 0b11, 0, objects);
    assert_eq!([9, 4, 4, 4, 4].map(&mut to), [1, 2, 2, 2, 1]);
    assert_eq!(loads[..2], [13, 12]);
}

/// Near is the player's own cluster and one a jump away, by whichever of its sectors the gate is; what is not known yet
/// says nothing.
#[test]
fn near_is_one_jump_from_the_players_cluster() {
    let plan = far();
    // Gates from 1 to 3 and from 3 to 4: places 0, 2 and 3.
    let way = |from: usize, to: usize| Some(matches!((from, to), (0, 2) | (2, 0) | (2, 3) | (3, 2)));
    let near = |home: usize| [0, 1, 2, 3, 4].map(|place| is_near(&plan, [home].into_iter(), place, way));
    let [yes, no] = [Some(true), Some(false)];
    assert_eq!(near(0), [yes, yes, yes, no, no]);
    assert_eq!(near(1), [yes, yes, yes, yes, no]);
    assert_eq!(near(4), [no, no, no, no, yes]);
    assert_eq!(is_near(&plan, [0, 4].into_iter(), 3, way), no);
    assert_eq!(is_near(&plan, [4, 2].into_iter(), 1, |_, _| None), yes);
    let half = |from: usize, to: usize| if (from, to) == (0, 1) { None } else { way(from, to) };
    assert_eq!(is_near(&plan, [0].into_iter(), 1, half), yes);
    assert_eq!(is_near(&plan, [0].into_iter(), 3, |_, _| None), None);
    assert_eq!(is_near(&plan, core::iter::empty(), 3, |_, _| None), no);
}

/// The players of a test game are read whole or not at all.
#[test]
fn the_players_of_a_test_are_read() {
    let some = tests(b"0x1f:900:2000,7:1:5").expect("two");
    assert_eq!(some[0], Test { sector: 0x1f, first: 900, last: 2000 });
    assert_eq!(some[1], Test { sector: 7, first: 1, last: 5 });
    assert_eq!((some[2], tests(b"")), (Test::default(), Some([Test::default(); 4])));
    for text in [&b"1:2"[..], b"1:2:3:4", b"x:1:2", b"1:1:1,1:1:1,1:1:1,1:1:1,1:1:1"] {
        assert_eq!(tests(text), None);
    }
}

/// Every sector has its own step for a row; one that just became nobody's comes at once and when its radars have looked, and
/// one with an owner has none.
#[test]
fn a_sector_that_was_handed_over_has_a_row_at_once_and_then_every_round() {
    let plan = far();
    let soon: Soon = [const { AtomicU64::new(0) }; NAMED_MAX];
    let rows = |from: u64| (from..from + 6).map(|tick| due(&plan, &soon, tick, 600)).collect::<Vec<_>>();
    // The places 3 and 4, the sectors 4 and 5, have an owner, and there is no sixth sector.
    assert_eq!(rows(1200), [Some(1), Some(2), Some(3), None, None, None]);
    plan.give(3, 0);
    soon[3].store(AT_ONCE, Relaxed);
    assert_eq!(rows(1205), [Some(4), None, None, None, None, None]);
    assert_eq!(rows(1203 + LOOKED), [None, None, Some(4), None, None, None]);
    assert_eq!(rows(1800), [Some(1), Some(2), Some(3), Some(4), None, None]);
    assert_eq!(due(&plan, &soon, 1800, 0), None);
}

/// The ways to 153 sectors take several looks at the begin: what the last of them finds free has not to wait anew.
#[test]
fn what_is_found_free_at_the_begin_was_always_free() {
    assert_eq!([600, 690, 899].map(|tick| found_free(tick, 600)), [1, 1, 1]);
    assert_eq!([900, 5_000].map(|tick| found_free(tick, 600)), [900, 5_000]);
}

/// Somebody comes to a new sector every 500 steps, and for five looks not all ways from there are known. A sector far from
/// everybody, free since step 1,110, gets its owner when its time is over all the same, but not in such a look: 2,010 is one.
/// With the clock set back by each of them it never got one.
#[test]
fn whoever_travels_does_not_keep_far_sectors_from_an_owner() {
    let mut since = 0;
    let mut ripe = (1_110..9_000).step_by(10).filter(|&tick| {
        let due = (tick % 500 >= 50).then_some(Due::Anyone);
        since = free_since(since, due, tick);
        is_ripe(since, due, false, STAYS, tick)
    });
    assert_eq!(ripe.next(), Some(2_050));
}

/// Not known is not the same as nobody near: no clock begins by it. And somebody near sets it back, as ever.
#[test]
fn a_clock_begins_and_ends_by_what_is_known() {
    assert_eq!([None, Some(Due::Nobody)].map(|due| free_since(0, due, 700)), [0, 0]);
    assert_eq!([Due::Anyone, Due::Slot(2)].map(|due| free_since(0, Some(due), 700)), [700, 700]);
    assert_eq!([Due::Anyone, Due::Slot(2)].map(|due| free_since(300, Some(due), 700)), [300, 300]);
    assert_eq!(free_since(300, Some(Due::Nobody), 700), 0);
    assert!(!is_ripe(0, Some(Due::Anyone), false, STAYS, 9_000));
    assert!(
        is_ripe(300, Some(Due::Slot(2)), false, STAYS, 360),
        "a player alone there waits for the line only"
    );
    assert!(!is_ripe(300, Some(Due::Slot(2)), true, STAYS, 360), "two were near it");
}

/// The owner's list is older than its record: who crossed the border since is left out, and one that is gone is missing still.
#[test]
fn who_has_crossed_since_the_list_is_not_handed_over() {
    let sector = 0xa31;
    // The ship, and the sector it lies in now; None: it is gone.
    let lies = [(0x91432, Some(sector)), (0x91066, Some(0x98a)), (0x9140a, None)];
    let find = |(ship, now): (u64, Option<u64>)| Found::of(now.map(|now| (ship, now == sector)));
    assert_eq!(lies.map(find), [Found::There(0x91432), Found::Crossed, Found::Gone]);
    assert_eq!(lies.map(|own| find(own).there()), [Some(0x91432), None, None]);
}

/// docks17-own2, step 3,044: player 2 sits in a ship with a pilot of its crew, their friend comes. Behind the opening that pilot
/// lets the ship be; the engineer aboard begins, and so does the pilot of every other ship.
#[test]
fn the_crews_pilot_leaves_a_ship_to_the_player_who_flies_it() {
    let engineer = 3;
    let begins = |is_flown| [PILOT, engineer].map(|script| is_theirs_to_begin(script, is_flown));
    assert_eq!(begins(true), [false, true]);
    assert_eq!(begins(false), [true, true]);
}
