//! Tests of what makes an order ready that has begun and that nobody is at.
extern crate std;

use std::vec;
use std::vec::Vec;

use x4::Address;

use super::events_tests::stays;
use super::numbers::each_in;
use super::orders::{self, READY};
use super::orders_tests::{NUMBER, STATE, order, ship};
use super::unattended::{is_left, is_made_ready, pilot_begins};
use crate::determinism::creation::id_maps::x4_needs::{
    BANK_ARRAY, BANK_BYTES, BANK_SLOTS, GROUP_BYTES, GROUP_FLAGS, SLOT_BITS,
};

/// Bytes from an order to the script that is at it.
const SCRIPT: usize = 0x50;

/// One that has begun or moves goods, and only when no script is at it.
#[test]
fn what_has_begun_and_has_no_script_is_left() {
    for state in 0..10 {
        assert_eq!(is_left(state, 0), state == 5 || state == 6, "{state}");
        assert!(!is_left(state, 0x1_4000_0000));
    }
}

/// A pilot who begins finds every order ready that has begun and that nobody is at, the one by default, too; one with a
/// script, one that ends and one that is only planned stay as they are. He finds nothing to do a second time.
#[test]
fn a_pilot_finds_ready_orders() {
    let with_script = order("Attack", 5, &[]);
    with_script.offset(SCRIPT).store_plain::<u64>(0x1_4000_0000);
    let queue = [order("DockAt", 5, &[]), order("TradePerform", 6, &[]), with_script, order("Wait", 3, &[])];
    let own = ship(&queue, Some(order("TradeRoutine", 5, &[])));
    let states = || -> Vec<u32> {
        let all = orders::queue(own).chain(orders::default_of(own));
        all.map(|order| order.offset(STATE).load_plain::<u32>()).collect()
    };
    pilot_begins(4699, own, 7);
    assert_eq!(states(), [READY, READY, 5, 3, READY]);
    assert!(orders::queue(own).chain(orders::default_of(own)).all(|order| !is_made_ready(order)));
    let ends = order("DockAt", 7, &[]);
    assert!(!is_made_ready(ends));
}

/// A list laid out as X4's gives every order in use under its own number, once, and nothing else: no trade, which has its number
/// from the same list.
#[test]
fn the_list_gives_every_order_once() {
    let map = stays(&[0; (BANK_ARRAY + 8 * 8) / 8]);
    let bank = stays(&vec![0; BANK_BYTES / 8]);
    let second = stays(&vec![0; BANK_BYTES / 8]);
    for (at, bank) in [(0, bank), (7, second)] {
        map.offset(BANK_ARRAY + at * 8).store_plain::<Address>(bank);
    }
    let put = |number: u32, object: Address| {
        let bank = map.offset(BANK_ARRAY + ((number - 1) / BANK_SLOTS) as usize * 8).load_plain::<Address>();
        let i = ((number - 1) % BANK_SLOTS) as usize;
        let group = bank.offset(i / 3 * GROUP_BYTES);
        group.offset(i % 3 * 8).store_plain::<Address>(object);
        let flags = group.offset(GROUP_FLAGS);
        flags.store_plain::<u32>(flags.load_plain::<u32>() | 1 << (0x10 + i % 3 * 4));
    };
    const KIND: Address = Address::new(0x1_42c6_9060);
    let named = |number: u32| {
        let own = order("Wait", 5, &[]);
        own.store_plain::<Address>(KIND);
        own.offset(NUMBER).store_plain::<u64>(3 << SLOT_BITS | u64::from(number));
        own
    };
    let numbers = [1, 2, 3, 4, 32768, 7 * BANK_SLOTS + 1];
    let all: Vec<Address> = numbers.iter().map(|&number| named(number)).collect();
    numbers.iter().zip(&all).for_each(|(&number, &own)| put(number, own));
    put(9, Address::NULL); // given to nobody, and not free
    put(10, named(11)); // not under its own number
    let trade = named(12);
    trade.store_plain::<Address>(Address::new(0x1_4290_0000));
    put(12, trade);
    let mut met = Vec::new();
    each_in(map, KIND, |own| met.push(own));
    assert!(met == all);
}
