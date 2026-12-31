//! Deals by drones without X4: what is told of them, and whose the drones of a traffic laid out as X4's are.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;

use super::air::{CAME, Flights, LOST, OFF, brings_home, drones_in, is_about};
use super::{AIR, KINDS};
use crate::perf::sector_owner::passing::names_at;

/// Everything `deals` has to tell.
fn told(deals: &Flights<4>) -> Vec<([u64; 3], u32, u32, u64)> {
    let mut all = vec![];
    deals.tell(|whose, what, amount, left| all.push((whose, what, amount, left)));
    all
}

/// Loads that land in one step are told as one, what was lost apart from it, and that the rest is called off once and last.
#[test]
fn what_came_of_a_flight_is_told_once() {
    let deals = Flights::<4>::new();
    assert!(deals.add([90, 7], 50, |_| false) && deals.add([80, 8], 51, |_| false));
    assert_eq!(
        (deals.sector(7), deals.sector(8), deals.sector(0), deals.sector(9)),
        (Some(50), Some(51), None, None)
    );
    assert!(told(&deals).is_empty());
    assert!(deals.is_off(7) && deals.comes(7, 20, 1) && deals.loses(8, 5) && deals.comes(7, 22, 2));
    assert!(!deals.comes(9, 1, 1) && !deals.loses(9, 1) && !deals.is_off(9) && !deals.is_off(0));
    let expected = [([90, 7, 50], CAME, 42, 2), ([90, 7, 50], OFF, 0, 0), ([80, 8, 51], LOST, 5, 0)];
    assert_eq!(told(&deals), expected);
    assert!(deals.is_off(7), "X4 asks again in every pass");
    assert!(told(&deals).is_empty());
}

/// A place that has another deal now has nothing of the one before it, not even what another thread of X4's says of it later.
#[test]
fn a_deal_that_is_over_leaves_nothing_behind() {
    let deals = Flights::<4>::new();
    assert!(deals.add([90, 7], 50, |_| false) && deals.comes(7, 20, 1) && deals.is_off(7));
    deals.remove(7);
    assert_eq!((deals.number(90), deals.is_any(), told(&deals).len()), (None, false, 0));
    assert!(deals.add([91, 8], 50, |_| false) && !deals.is_off(7));
    assert_eq!((deals.number(90), deals.number(91), told(&deals).len()), (None, Some(8), 0));
    deals.clear();
    assert_eq!((deals.number(91), deals.is_any()), (None, false));
}

/// Those that are over make room; when none is, the new one is refused.
#[test]
fn deals_that_are_over_make_room() {
    let deals = Flights::<4>::new();
    assert!((1..=4).all(|own| deals.add([90 + own, own], 50, |_| false)));
    assert!(!deals.add([95, 5], 50, |_| false));
    assert!(deals.add([95, 5], 50, |own| own == 2 || own == 3));
    let known = [1, 2, 3, 4, 5].map(|own| deals.sector(own).is_some());
    assert_eq!(known, [true, false, false, true, true]);
}

/// What still flies in one sector ends in the order of the names, whatever numbers and places the deals have on each PC.
#[test]
fn the_rest_lands_in_one_order() {
    let [one, two] = [Flights::<4>::new(), Flights::<4>::new()];
    assert!([[90, 1], [70, 2], [80, 3], [60, 4]].iter().all(|&own| one.add(own, 50 + own[1] / 4, |_| false)));
    assert!([[80, 9], [60, 8], [90, 7], [70, 6]].iter().all(|&own| two.add(own, 50, |_| false)));
    let mut room = [[0; 2]; 4];
    let used = one.take(|_, sector| sector == 50, &mut room);
    assert_eq!(room[..used], [[70, 2], [80, 3], [90, 1]]);
    assert!(one.is_any() && one.take(|_, sector| sector == 50, &mut room) == 0);
    let used = two.take(|number, _| number != 8, &mut room);
    assert_eq!(room[..used], [[70, 6], [80, 9], [90, 7]]);
}

/// A load is told by the deal and its two sides, and what is about none of them may go by.
#[test]
fn a_load_names_its_deal() {
    assert_eq!(names_at(AIR), Some(0b111));
    assert!((KINDS[0]..=KINDS[1]).contains(&AIR));
}

/// Words of X4's memory that stay where they are.
type Words = Box<[usize]>;

/// `count` words with these at these bytes. `all` keeps them.
fn keep(all: &mut Vec<Words>, count: usize, with: &[(usize, usize)]) -> usize {
    let mut own = vec![0; count].into_boxed_slice();
    with.iter().for_each(|&(at, word)| own[at / 8] = word);
    all.push(own);
    all.last_mut().map_or(0, |own| own.as_mut_ptr() as usize)
}

/// A traffic with one list from 5 to 6, and `lots` of drones in it: the deal, their macro, how many, whether they return.
fn traffic(all: &mut Vec<Words>, lots: &[(usize, usize, usize, bool)]) -> Address {
    let mut places = vec![];
    for &(trade, thing, many, returns) in lots {
        let returns = usize::from(returns) << 8; // the byte behind the one at 0x48
        places.push(keep(all, 0x58 / 8, &[(0x18, many), (0x30, trade), (0x40, thing), (0x48, returns)]));
    }
    let ends = |all: &mut Vec<Words>, places: Vec<usize>| {
        let count = places.len();
        all.push(places.into_boxed_slice());
        let first = all[all.len() - 1].as_ptr() as usize;
        [first, first + count * 8]
    };
    let [first, end] = ends(all, places);
    let list = keep(all, 200 / 8, &[(0x10, first), (0x18, end), (0x60, 5), (0x68, 6)]);
    let [first, end] = ends(all, vec![list]);
    Address::new(keep(all, 0x290 / 8, &[(0xc0, first), (0xc8, end)]))
}

/// The drones of a deal are whose they set out from, and on their way back whose they fly to. They are brought home once, and
/// after that none of them has a deal or a home.
#[test]
fn drones_are_brought_home_once() {
    let mut all = vec![];
    let own = traffic(
        &mut all,
        &[(77, 0x1000, 1, false), (77, 0x2000, 1, true), (0, 0x1000, 1, false), (77, 0x1000, 2, true)],
    );
    let of = |runtime: u64| {
        let mut found = vec![];
        drones_in(own, runtime, &mut |thing: Address, many| found.push((thing.value(), many)));
        found
    };
    assert_eq!((of(5), of(6), of(7)), (vec![(0x1000, 1)], vec![(0x2000, 1), (0x1000, 2)], vec![]));
    assert!(is_about(own, &[9, 6]) && is_about(own, &[5]) && !is_about(own, &[7, 9]));
    let mut home = vec![];
    let many = brings_home(own, |runtime, thing, many| home.push((runtime, thing.value(), many)));
    assert_eq!((many, home), (4, vec![(5, 0x1000, 1), (6, 0x2000, 1), (6, 0x1000, 2)]));
    assert_eq!((of(5), of(6)), (vec![], vec![]));
    assert_eq!(brings_home(own, |_, _, _| panic!("again")), 0);
}
