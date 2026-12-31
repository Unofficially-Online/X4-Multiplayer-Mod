//! Which mission script it is about, and which ships it leaves alone.
extern crate std;

use std::vec;

use x4::Address;

use super::asks::NAME;
use super::{bails, orders};

/// `text` as a mission script's name.
fn name(text: &[u8]) -> [u8; NAME] {
    let mut name = [0; NAME];
    name[..text.len()].copy_from_slice(text);
    name
}

/// By its whole name.
#[test]
fn only_that_script_is_meant() {
    assert!(bails::is_named(&name(bails::SCRIPT)));
    for own in
        [&b""[..], b"Notifications", b"Notifications.PlayerOwnedShipAttacks2", b"notifications.PlayerOwned"]
    {
        assert!(!bails::is_named(&name(own)));
    }
}

/// What counts is the order at work, the first or a later one, and what the ship does without one when there is none.
#[test]
fn the_order_at_work_says_whether_a_ship_is_left_alone() {
    let order = |state: u32| {
        let mut words = vec![0_u64; 16];
        words[4] = u64::from(state);
        words
    };
    let (flies, critical) = (order(5), order(6));
    let is_critical = |queue: &[&vec::Vec<u64>], now: u64, default: Option<&vec::Vec<u64>>| {
        let queue: vec::Vec<u64> = queue.iter().map(|own| own.as_ptr() as u64).collect();
        let mut ship = vec![0_u64; 0x508 / 8];
        let ends = queue.as_ptr_range();
        (ship[0x4b0 / 8], ship[0x4b8 / 8]) = (ends.start as u64, ends.end as u64);
        ship[0x4e0 / 8] = now;
        ship[0x4f8 / 8] = default.map_or(0, |own| own.as_ptr() as u64);
        orders::at_work(Address::new(ship.as_ptr() as usize)).is_some_and(orders::is_critical)
    };
    assert!(is_critical(&[&critical, &flies], 0, None));
    assert!(!is_critical(&[&critical, &flies], 1, None));
    assert!(is_critical(&[], 0, Some(&critical)));
    assert!(!is_critical(&[&flies], 0, Some(&critical)));
    assert!(!is_critical(&[], 0, None));
}
