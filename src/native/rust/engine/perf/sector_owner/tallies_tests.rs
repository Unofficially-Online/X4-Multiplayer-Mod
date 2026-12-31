//! The order of what a condition counted, and the number made of it.
use super::tallies::{Thing, in_order, one_number};

/// Two PCs come to the same things in another order, at other places. Both then have them by their keys, those without one
/// behind them.
#[test]
fn both_have_one_order() {
    const NONE: u64 = Thing::NAMELESS;
    let of = |all: [(u64, u64); 5], far: usize| {
        all.map(|(key, runtime)| Thing { key, runtime, object: far + runtime as usize * 0x100 })
    };
    let mut here = of([(9, 21), (NONE, 24), (3, 22), (NONE, 23), (5, 20)], 0x1_0000);
    let mut there = of([(5, 20), (NONE, 23), (9, 21), (NONE, 24), (3, 22)], 0x7_0000);
    in_order(&mut here);
    in_order(&mut there);
    let runtimes = |own: &[Thing; 5]| own.map(|own| own.runtime);
    assert_eq!(runtimes(&here), [22, 20, 21, 23, 24]);
    assert_eq!(runtimes(&here), runtimes(&there));
    assert!(here.iter().all(|own| own.object == 0x1_0000 + own.runtime as usize * 0x100));
}

/// Another number for another thing, for one more, and for another order.
#[test]
fn the_number_asks_for_the_order() {
    let of = |keys: &[u64]| one_number(keys.iter().copied());
    assert_eq!(of(&[1, 2, 3]), of(&[1, 2, 3]));
    assert_ne!(of(&[1, 2, 3]), of(&[1, 2, 4]));
    assert_ne!(of(&[1, 2, 3]), of(&[1, 2]));
    assert_ne!(of(&[1, 2, 3]), of(&[2, 1, 3]));
}
