//! Drones on their way home in memory laid out as X4's: which are at home at once, and that X4 gives none of them back again.
extern crate std;
use std::{vec, vec::Vec};

use x4::Address;

use super::returning::in_the_air;
use super::traffic_tests::{Kind, Words, is_build, is_repair, is_trade, traffic, zone_with};

/// Traffic that nothing was sent out for: what the stations of a zone had before X4 renewed it.
extern "C" fn is_nothing(_: Address, _: u32) -> u8 {
    0
}

/// A zone with a repair and a build that are over, a deal and the old traffic of its stations that are, too, and a repair that goes
/// on, each of another ship or station.
fn a_zone(all: &mut Vec<Words>) -> Address {
    let mut there = vec![];
    let [repair, build, trade, old]: [Kind; 4] = [is_repair, is_build, is_trade, is_nothing];
    for (kind, runtime, many, over) in [
        (repair, 5, 3, 99.5),
        (build, 6, 2, 99.5),
        (trade, 7, 4, 99.5),
        (old, 9, 6, 99.5),
        (repair, 8, 1, -1.0),
    ] {
        let own = traffic(all, kind, runtime, many, 0x1000 + runtime);
        Address::new(own + 0xe0).store_plain::<f64>(over);
        there.push(own);
    }
    zone_with(all, &there, true)
}

/// Who is on the way home in `zone`, and how many.
fn all_in(zone: Address, at_once: bool) -> Vec<(u64, u32)> {
    let mut found = vec![];
    in_the_air(zone, 100.0, at_once, |home, _, many| found.push((home, many)));
    found
}

/// THE FAULT: on the PC that had them in the air X4 gave them back later, and to a slot. Once they are at home they are
/// nobody's in the traffic, so neither X4 nor a second look finds them; what brings goods and what still works is left alone.
#[test]
fn who_is_on_the_way_home_comes_home_once() {
    let mut all = vec![];
    let zone = a_zone(&mut all);
    assert_eq!(all_in(zone, true), [(5, 3), (6, 2)]);
    assert!(all_in(zone, true).is_empty());
}

/// The red twin, `X4MP_DRONES_HOME=0`, only counts: X4 still gives each of them back.
#[test]
fn without_the_switch_they_are_only_counted() {
    let mut all = vec![];
    let zone = a_zone(&mut all);
    assert_eq!(all_in(zone, false), [(5, 3), (6, 2)]);
    assert_eq!(all_in(zone, false), [(5, 3), (6, 2)]);
}
