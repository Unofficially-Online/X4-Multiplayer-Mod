//! What is closest to a ship is the same thing on every PC, whatever else each of them has there.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::closest::first;

/// Two stations, the second one nearer,
const FAR: usize = 0x1000;
const NEAR: usize = 0x2000;
/// and ships.
const SHIPS: usize = 0x9000;

/// X4's answer on a PC that has `there` in the zone, when only stations count; how often it put them in order, and how
/// many its list has then.
fn asked(there: &[usize]) -> (usize, u32, usize) {
    let mut there: Vec<usize> = there.to_vec();
    let begin = there.as_mut_ptr().expose_provenance();
    let end = begin + there.len() * 8;
    let mut list = [begin, end, end];
    let at = Address::new(list.as_mut_ptr().expose_provenance());
    let mut sorts = 0;
    let own = first(
        at,
        |object| object.value() < SHIPS,
        || {
            sorts += 1;
            let [begin, end] = at.load_plain::<[usize; 2]>();
            let place = |i: usize| Address::new(begin + i * 8);
            let mut all: Vec<usize> =
                (0..(end - begin) / 8).map(|i| place(i).load_plain::<usize>()).collect();
            all.sort_unstable_by_key(|&own| usize::MAX - own);
            all.iter().enumerate().for_each(|(i, &own)| place(i).store_plain::<usize>(own));
        },
    );
    let [begin, end] = at.load_plain::<[usize; 2]>();
    (own.value(), sorts, (end - begin) / 8)
}

/// Each PC has other ships there, before the stations and behind them.
#[test]
fn the_nearest_station_is_the_answer_on_every_pc() {
    assert_eq!(asked(&[SHIPS, FAR, SHIPS + 8, NEAR]), (NEAR, 1, 1));
    assert_eq!(asked(&[FAR, NEAR, SHIPS + 16]), (NEAR, 1, 1));
    assert_eq!(asked(&[NEAR, FAR]), (NEAR, 1, 1));
}

/// X4 puts one thing in no order.
#[test]
fn one_station_is_the_answer_as_it_is() {
    assert_eq!(asked(&[SHIPS, FAR]), (FAR, 0, 1));
}

/// Then X4's list is empty, as it is when nothing is there.
#[test]
fn ships_alone_are_no_answer() {
    assert_eq!(asked(&[SHIPS, SHIPS + 8]), (0, 0, 0));
    assert_eq!(asked(&[]), (0, 0, 0));
}
