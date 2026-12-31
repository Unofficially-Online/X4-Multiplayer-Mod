//! What an ask says, whom a ship is given to, and the order of what a fleet lacks. X4's own part runs in the game only.
extern crate std;

use std::vec;
use std::vec::Vec;

use x4::Address;

use super::wanted::{few, got, in_order, is_got, made_for, marks, of_marks};
use super::{lacks, wishes};

/// Words of a node of X4's trees: the one above, those before and behind, the colour, the key, what stands under it.
const NODE: usize = 6;

/// A tree of X4's with these keys and what stands under each, in this order. The anchor comes first.
fn tree(held: &[(u64, u64)]) -> Vec<u64> {
    let mut all = vec![0; (held.len() + 1) * NODE];
    let first = all.as_mut_ptr().expose_provenance();
    let node = |i: usize| (first + i * NODE * 8) as u64;
    all[4] = node(usize::from(!held.is_empty())); // the first of them, the anchor when there is none
    all[1] = all[4];
    for (i, &(key, under)) in held.iter().enumerate() {
        let own = &mut all[(i + 1) * NODE..][..NODE];
        own[0] = node(i);
        own[2] = if i + 1 < held.len() { node(i + 2) } else { 0 };
        (own[4], own[5]) = (key, under);
    }
    all
}

/// Its anchor.
fn anchor(tree: &mut [u64]) -> Address {
    Address::new(tree.as_mut_ptr().expose_provenance())
}

/// What its nodes hold now.
fn held(tree: &[u64]) -> Vec<(u64, u64)> {
    tree.chunks(NODE).skip(1).map(|node| (node[4], node[5])).collect()
}

#[test]
fn how_many_ships_a_fleet_gets_comes_out_as_it_went_in() {
    for ask in [(false, -1), (true, -1), (false, 0), (true, 10), (false, i32::MAX), (true, i32::MIN)] {
        assert_eq!(of_marks(marks(ask.0, ask.1)), ask);
    }
}

#[test]
fn that_a_ship_was_given_is_no_ask_for_one() {
    let given = got(0x51, 900);
    assert_eq!((is_got(&given), given[lacks::STEP]), (Some(0x51), 900));
    // A station, a job, a zone; and the same said once more by a PC that could not make it.
    let ask = wishes::told([0x51, 0x77, 0x99, 0], 3, 900);
    assert_eq!((is_got(&ask), is_got(&lacks::lacking(&ask))), (None, None));
}

#[test]
fn a_yard_is_asked_for_as_many_ships_as_an_order_has_made() {
    let (ships, count) = few([0x51, 0x52, 0x53].into_iter());
    assert_eq!(ships[..count], [0x51, 0x52, 0x53]);
    assert_eq!(few(core::iter::empty()).1, 0, "nobody is asked for nothing");
    let (ships, count) = few(1..);
    assert_eq!(
        (count, ships[count - 1]),
        (10, 10),
        "X4's order has no more made; the rest waits for its mission script"
    );
}

#[test]
fn a_station_gets_each_ship_it_asked_for_once() {
    let mut own = tree(&[(0x51, 7), (0x52, 8), (0x53, 7)]);
    let asked = anchor(&mut own);
    assert_eq!(made_for(asked, 7, |_| true), Some(0x51));
    assert_eq!(made_for(asked, 7, |ship| ship != 0x51), Some(0x53));
    assert_eq!(made_for(asked, 7, |ship| ship == 0x52), None, "that one is another station's");
    assert_eq!(made_for(asked, 9, |_| true), None);
    assert_eq!(made_for(anchor(&mut tree(&[])), 7, |_| true), None);
}

#[test]
fn two_pcs_with_the_jobs_at_other_addresses_have_one_order() {
    // The same three jobs, by the last digit, with how many ships of each: X4 orders them by the address.
    let mut one = tree(&[(0x1003, 30), (0x2001, 10), (0x3002, 20)]);
    let mut other = tree(&[(0x5001, 10), (0x6002, 20), (0x7003, 30)]);
    let name = |job: Address| job.value() as u64 & 0xf;
    in_order(anchor(&mut one), name);
    in_order(anchor(&mut other), name);
    assert_eq!(held(&one), [(0x2001, 10), (0x3002, 20), (0x1003, 30)]);
    assert_eq!(held(&other), [(0x5001, 10), (0x6002, 20), (0x7003, 30)], "it was right already");
}
