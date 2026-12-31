//! Both ways on whole maps: a search's start and end taken out one after the other, every word of the map compared.
use x4::Global;

use super::super::index::tests::{MAP_WORDS, add_place, close_up, connect, empty, unlink, whole};
use super::*;

/// Places that stay.
const PLACES: usize = 24;
/// Connections that stay.
const CONNECTIONS: usize = 60;
/// Connections at most of a search's two ends, one between them included; the one with itself comes on top.
const HUNG: usize = 2 * PLACES + 1;
/// Words of a map with room for all of them.
const WORDS: usize = MAP_WORDS + 6 * (PLACES + 2) + 12 * (CONNECTIONS + HUNG + 1);

/// The map, always at the same address, so that its words can be compared.
static SPACE: Global<[usize; WORDS]> = Global::new([0; WORDS]);
/// The map as X4's way left it.
static KEPT: Global<[usize; WORDS]> = Global::new([0; WORDS]);

/// X4's functions, as the tests have them.
const X4: TakingOut = TakingOut { whole, close_up, unlink };
/// The start and the end.
const ENDS_OF_SEARCH: [usize; 2] = [777, 333];

/// A map with a search's two ends hung in, always the same for one `seed`; how many connections hang on them.
/// `closed`: the start is also connected with itself, which the direct way leaves to X4.
fn made(seed: u64, closed: bool) -> (usize, usize) {
    (0..WORDS).for_each(|i| SPACE.set_at(i, 0));
    let map = SPACE.as_ptr() as usize;
    let mut dice = seed;
    let mut drawn = |below: usize| {
        dice = dice.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (dice >> 33) as usize % below
    };
    let hung: [bool; HUNG] = core::array::from_fn(|_| drawn(3) != 0);
    let count = hung.iter().filter(|&&is| is).count() + usize::from(closed);
    // No free entry stays: X4's lists of free ones are empty at the first taking out.
    empty(map, PLACES + 2, CONNECTIONS + count);
    let place = |i: usize| 100 + 40 * i;
    (0..PLACES).for_each(|i| add_place(map, place(i)));
    for _ in 0..CONNECTIONS {
        let one = drawn(PLACES);
        connect(map, [place(one), place((one + 1 + drawn(PLACES - 1)) % PLACES)], drawn(1000));
    }
    let [start, end] = ENDS_OF_SEARCH;
    add_place(map, start);
    add_place(map, end);
    if closed {
        connect(map, [start, start], 1);
    }
    for (i, _) in hung.iter().enumerate().filter(|&(_, &is)| is) {
        // Start and end mixed, so that the row shifts under the end's at the first taking out.
        let ends = match (i, i % 2) {
            (0, _) => [start, end],
            (_, 0) => [start, place((i - 1) / 2)],
            _ => [place(i / 2), end],
        };
        connect(map, ends, drawn(1000));
    }
    (map, count)
}

/// `DIRECT` now.
fn direct_now() -> [u64; 4] {
    DIRECT.each_ref().map(|number| number.load(Relaxed))
}

/// The direct way and X4's leave the same map; the comparison finds nothing; what it cannot do is left to X4.
#[test]
fn both_ways_leave_the_same_map() {
    for seed in 0..40 {
        for closed in [false, true] {
            let (map, count) = made(seed, closed);
            ENDS_OF_SEARCH.iter().for_each(|&place| whole(map, place as u64));
            assert_eq!(index::links(map), CONNECTIONS);
            (0..WORDS).for_each(|i| KEPT.set_at(i, SPACE.at(i)));
            let same = || (0..WORDS).all(|i| KEPT.at(i) == SPACE.at(i));
            for way in [direct, compared] {
                assert_eq!(made(seed, closed), (map, count));
                assert!(!same());
                let before = direct_now();
                begin();
                ENDS_OF_SEARCH.iter().for_each(|&place| way(&X4, map, place as u64));
                assert!(same(), "{seed} {closed}");
                let after = direct_now();
                let [found, wrong, order, left] = [0, 1, 2, 3].map(|i| after[i] - before[i]);
                assert_eq!([wrong, order], [0; 2]);
                if closed {
                    assert!(left >= 1);
                } else {
                    assert_eq!([found, left], [2 * count as u64, 0]);
                }
            }
        }
    }
}
