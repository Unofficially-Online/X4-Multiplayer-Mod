//! Ore only the owner knows of is in no hold for a script from outside.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::dug::{Loads, keep_wares, set_amounts};

/// A miner, and its ware.
const MINER: u64 = 7;
/// See `MINER`.
const ORE: u64 = 0x0e;

/// Memory that stays, holding `words`; its address.
fn stays(words: Vec<u64>) -> Address {
    Address::new(Box::leak(words.into_boxed_slice()).as_ptr().expose_provenance())
}

/// What was dug waits for its own record: the same ship, ware and amount, the oldest first; one that never comes goes.
#[test]
fn a_load_waits_for_its_record() {
    let loads = Loads::<3>::new();
    assert!(
        loads.add((MINER, ORE, 40, 100)) && loads.add((MINER, ORE, 40, 90)) && loads.add((8, ORE, 5, 95))
    );
    assert!(!loads.add((9, ORE, 1, 96)), "no room");
    assert_eq!((loads.of(MINER, ORE), loads.of(MINER, 3), loads.of(8, ORE), loads.of(0, 0)), (80, 0, 5, 0));
    assert!(loads.take(MINER, ORE, 41).is_none() && loads.take(9, ORE, 40).is_none(), "another one");
    assert_eq!(loads.take(MINER, ORE, 40), Some(false));
    assert_eq!((loads.forget_before(95), loads.many()), (0, 2), "the one of step 90 came back first");
    assert!(loads.take(MINER, ORE, 40) == Some(false) && !loads.has(MINER) && loads.has(8) && !loads.has(0));
    assert_eq!((loads.forget_before(96), loads.many()), (1, 0));
}

/// THE FAULT of test-goon-0503, step 16,722: the owner's search found a miner by ore nobody else knew of. A ware goes out of
/// X4's list, the others stay in their order, whether they stand in the list itself or beside it.
#[test]
fn a_ware_goes_out_of_x4s_list() {
    let beside = stays([11, 12, 13, 14, 15].to_vec());
    let (short, long) =
        (stays([21, 22, 23, 0, 4, 3].to_vec()), stays([beside.value() as u64, 0, 0, 0, 8, 5].to_vec()));
    let words = |at: Address, many: usize| -> Vec<u64> {
        (0..many).map(|i| at.offset(i * 8).load_plain::<u64>()).collect()
    };
    assert_eq!(keep_wares(short, |ware| ware.value() != 22), 1);
    assert_eq!((words(short, 2), short.offset(0x28).load_plain::<usize>()), ([21, 23].to_vec(), 2));
    assert_eq!(keep_wares(long, |ware| ware.value() % 2 == 0), 3);
    assert_eq!((words(beside, 2), long.offset(0x28).load_plain::<usize>()), ([12, 14].to_vec(), 2));
    assert_eq!(keep_wares(long, |_| true), 0);
}

/// An amount is written as X4 keeps it: mixed with the ware, and that with the place it stands in.
#[test]
fn an_amount_is_less_in_x4s_list() {
    let list = stays([0, 0, 0, 0, 2, 2].to_vec());
    for (i, (ware, much)) in [(0x1_2345_6780_u64, 40_u32), (0x1_8765_4320, 7)].into_iter().enumerate() {
        let at = list.offset(i * 16);
        let hidden = ware ^ at.value() as u64;
        let mixed = 0xabcd_0000_0000_0000 | u64::from(much ^ hidden as u32 & 0x7fff_ffff);
        at.store_plain::<[u64; 2]>([hidden, mixed]);
    }
    let seen = || {
        let mut all = Vec::new();
        set_amounts(list, |ware, much| {
            all.push((ware.value(), much));
            much
        });
        all
    };
    assert_eq!(seen(), [(0x1_2345_6780, 40), (0x1_8765_4320, 7)]);
    assert_eq!(
        set_amounts(list, |ware, much| if ware.value() == 0x1_2345_6780 { much - 40 } else { much }),
        1
    );
    assert_eq!(seen(), [(0x1_2345_6780, 0), (0x1_8765_4320, 7)]);
    assert_eq!(list.offset(24).load_plain::<u64>() >> 48, 0xabcd, "the rest of the word stays");
}

/// A ship's hold was set to what it had before: the ore dug since is in it no longer, a look has nothing to hide, and the
/// record puts it in on the owner, too. What is dug behind that is in the hold as ever.
#[test]
fn ore_that_was_taken_back_comes_again() {
    let loads = Loads::<4>::new();
    for (ware, much, tick) in [(ORE, 40, 100), (ORE + 1, 7, 101)] {
        assert!(loads.add((MINER, ware, much, tick)));
    }
    loads.taken_back(MINER, ORE);
    loads.taken_back(0, 0);
    assert!(loads.add((MINER, ORE, 40, 102)));
    assert_eq!([ORE, ORE + 1].map(|ware| loads.of(MINER, ware)), [40, 7]);
    assert_eq!([(); 3].map(|()| loads.take(MINER, ORE, 40)), [Some(true), Some(false), None]);
    loads.taken_back(MINER, ORE + 1);
    assert!(!loads.has(MINER) && loads.many() == 1);
    assert_eq!((loads.forget_before(101), loads.forget_before(102)), (0, 1));
}
