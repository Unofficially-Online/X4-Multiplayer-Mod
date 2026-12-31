extern crate std;

use core::sync::atomic::AtomicUsize;

use super::spent::{First, Laps, is_counted, marked};

/// Whose a sector is, by its place in memory: every place in the list, and those between.
#[test]
fn whose_a_sector_is() {
    let all = [0x1000 | 1, 0x1040 | 2, 0x1080, 0x2000 | 2].map(AtomicUsize::new);
    assert_eq!([0x1000, 0x1040, 0x1080, 0x2000].map(|own| marked(&all, own)), [1, 2, 0, 2]);
    assert_eq!([0, 0x0fff, 0x1020, 0x1044, 0x3000].map(|own| marked(&all, own)), [0; 5]);
    assert_eq!(marked(&[], 0x1000), 0);
}

/// About one step in so many, and not always the same one of a round of the game's.
#[test]
fn the_steps_that_are_counted() {
    assert!(!(0..100).any(|tick| is_counted(tick, 0)));
    assert!((0..100).all(|tick| is_counted(tick, 1)));
    let counted = (0..32_000).filter(|&tick| is_counted(tick, 32)).count();
    assert!((850..1150).contains(&counted), "{counted}");
    for round in [12, 64] {
        let places: std::collections::HashSet<_> =
            (0..32_000u64).filter(|&tick| is_counted(tick, 32)).map(|tick| tick % round).collect();
        assert_eq!(places.len(), round as usize);
    }
}

/// The first notes of a sector: timed when it is asked for, and what is done in their middle is done either way.
#[test]
fn the_laps_of_the_first_notes() {
    for timed in [false, true] {
        let mut laps = Laps::new(timed);
        laps.lap(First::List);
        let mut ran = 0;
        laps.apart(First::Stores, || {
            std::thread::sleep(std::time::Duration::from_millis(2));
            ran += 1;
        });
        let whole = laps.over(7);
        assert!(ran == 1 && (whole >= 2_000_000) == timed, "{timed} {whole}");
    }
}
