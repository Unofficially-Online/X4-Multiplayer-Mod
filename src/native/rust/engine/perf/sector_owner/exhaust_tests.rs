//! Tests of what hurts behind a big ship's engines when a sector opens.
use x4::Address;
use x4::data::area_damage_sensor::proposed as sensor;

use super::exhaust::{Engine, in_order, is_over, lasts};

/// A sensor as X4 has it, in words of 8 bytes.
type Bytes = [u64; 0x48];

/// One of the thing `source`, which `began` then and `lasts` so long (-1: as long as that is near). It is switched off.
fn one(source: u64, began: f64, lasts: f64) -> Bytes {
    let mut own = [0; 0x48];
    own[sensor::SOURCE / 8] = source;
    own[sensor::BEGAN.offset / 8] = began.to_bits();
    own[sensor::LAST.offset / 8] = (-1.0_f64).to_bits();
    own[sensor::LASTS.offset / 8] = lasts.to_bits();
    own
}

/// X4's question whether a sensor is over (0x87b790), at the game time `now`, behind its first look at it in the same step
/// (0x841720). Whether its source is near is asked after that.
fn x4_drops(own: &mut Bytes, now: f64) -> bool {
    let time = |own: &Bytes, at: usize| f64::from_bits(own[at / 8]);
    if time(own, sensor::LAST.offset) <= -0.9999 {
        own[sensor::BEGAN.offset / 8] = now.to_bits();
    }
    own[sensor::LAST.offset / 8] = now.to_bits();
    let lasts = time(own, sensor::LASTS.offset);
    lasts > -0.9999 && lasts + time(own, sensor::BEGAN.offset) < now
}

/// Two PCs list the ships of a sector in another order and have numbers of their own for the engines: they make the sensors ship by
/// ship in the same order, the engines of each as they were built.
#[test]
fn every_pc_makes_them_in_one_order() {
    let order = |mut engines: [Engine; 4]| {
        in_order(&mut engines);
        engines.map(|(ship, _, runtime)| (ship, runtime % 10))
    };
    let here = order([(9, 0, 101), (9, 1, 102), (4, 2, 103), (4, 3, 104)]);
    let there = order([(4, 0, 903), (4, 1, 904), (9, 2, 901), (9, 3, 902)]);
    assert_eq!(here, there);
    assert_eq!(here, [(4, 3), (4, 4), (9, 1), (9, 2)]);
}

/// What is to go is over for X4, also when it was switched off before, and nothing else is.
#[test]
fn x4_drops_what_is_to_go() {
    let mut off = one(5, 4632.804, -1.0);
    assert!(!x4_drops(&mut off.clone(), 4700.0), "X4 itself would ask how near its source is");
    is_over(Address::new(off.as_mut_ptr() as usize));
    assert!(x4_drops(&mut off, 4700.0));
}

/// A blast and nobody's sensor are left alone.
#[test]
fn what_is_over_by_itself_is_left_alone() {
    let lasts = |source, time| lasts(Address::new(one(source, 10.0, time).as_ptr() as usize));
    assert!(lasts(5, -1.0), "an engine's");
    assert!(!lasts(5, 0.5), "a blast");
    assert!(!lasts(0, -1.0), "nobody's");
}
