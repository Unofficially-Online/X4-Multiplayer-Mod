//! When a coordination point is full, and who goes on by the word that says so. X4's own release no test without a game shows.
extern crate std;

use x4::Address;

use super::points::{BY_ITSELF, Point, REACHED, how_far};
use super::points_tests::{node, order};
use super::records::{DOORS, RELEASE};
use super::released::{is_full, lets_copies_go, place, stays_full};

/// The word has one door, and makes nothing with a number of this PC's own.
#[test]
fn a_release_has_a_door() {
    let mut doors = DOORS.iter().filter(|door| (door.first..=door.last).contains(&RELEASE));
    assert!(doors.next().is_some_and(|door| !door.own_numbers));
    assert!(doors.next().is_none());
}

/// All are there, or the first one is enough, as the player has set it; nobody there, or no switch on, is never enough.
#[test]
fn a_point_is_full_as_its_player_wants() {
    let orders = [order(4, 3), order(4, 2)];
    let list = [orders[0].at(), orders[1].at()];
    let says = |[all, first]: [u32; 2], reached: u32| {
        let own = node(4, &list, reached).word(BY_ITSELF[0], all).word(BY_ITSELF[1], first);
        is_full(&Point::behind(own.at().offset(BY_ITSELF[0])))
    };
    assert_eq!([0, 1, 2].map(|reached| says([1, 0], reached)), [false, false, true]);
    assert_eq!([0, 1, 2].map(|reached| says([0, 1], reached)), [false, true, true]);
    assert_eq!([0, 1, 2].map(|reached| says([0, 0], reached)), [false; 3]);
}

/// Copies that have come there are let go without X4, and only they: its count keeps who is left for it.
#[test]
fn only_copies_that_are_there_go_without_x4() {
    let orders = [order(4, 3), order(4, 3), order(4, 2)];
    let list = [0, 1, 2].map(|i: usize| orders[i].at());
    let own = node(4, &list, 2);
    lets_copies_go(&Point::behind(own.at().offset(BY_ITSELF[0])), |order: Address| order != list[1]);
    assert_eq!(list.map(how_far), [4, 3, 2]);
    assert_eq!(own.at().offset(REACHED).load_plain::<u32>(), 1);
}

/// The ten points of every company have a place each.
#[test]
fn every_companys_points_have_their_own_place() {
    let all = (0..16u32).flat_map(|company| (1..=10).map(move |point| place(1000 * company + point)));
    let places: std::collections::BTreeSet<usize> = all.collect();
    assert_eq!(places.len(), 160);
    assert!(places.last().is_some_and(|&last| last < 256));
}

/// A point that stays full for more than a hundred steps counts once, and again only after it was not full.
#[test]
fn a_point_that_stays_full_counts_once() {
    let mut since = 0;
    let mut look = |is_full: bool, tick: u64| {
        let (next, is_stuck) = stays_full(since, is_full, tick);
        since = next;
        is_stuck
    };
    let steps = [(true, 16), (true, 112), (true, 128), (true, 400), (false, 416), (true, 432), (true, 528)];
    let counts = steps.map(|(is_full, tick)| look(is_full, tick));
    assert_eq!(counts, [false, false, true, false, false, false, false]);
    assert!(look(true, 544));
}
