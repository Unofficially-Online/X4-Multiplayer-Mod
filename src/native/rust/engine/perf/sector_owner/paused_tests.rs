//! The tests of `paused`.
extern crate std;

use core::sync::atomic::AtomicUsize;
use std::vec::Vec;

use x4::data::component;
use x4::{Address, lockstep};

use super::paused::{HELD, ends_before, has, is_rest, may_sleep, sector_of};

#[test]
fn a_sector_that_stands_is_found() {
    let all: Vec<_> = [0x10usize, 0x40, 0x41, 0x900].into_iter().map(AtomicUsize::new).collect();
    for own in [0x10, 0x40, 0x41, 0x900] {
        assert!(has(&all, own));
    }
    for own in [0, 0x11, 0x42, 0x901, usize::MAX] {
        assert!(!has(&all, own));
    }
    assert!(!has(&[], 0x10), "no sector stands");
}

#[test]
fn a_ship_lies_in_the_sector_above_it() {
    const SECTORS: usize = 0x1234;
    // Each begins with its functions, and names what it lies in.
    let mut all = [[0usize; 32]; 4];
    let places: Vec<usize> = all.iter().map(|own| own.as_ptr() as usize).collect();
    let up = component::PARENT.offset / size_of::<usize>();
    for (at, functions) in [0x9999, 0x8888, SECTORS, 0x7777].into_iter().enumerate() {
        all[at][0] = functions;
        all[at][up] = places.get(at + 1).copied().unwrap_or(0);
    }
    let of = |at: usize| sector_of(Address::new(all[at].as_ptr() as usize), SECTORS);
    assert_eq!(of(0), places[2], "the ship, its zone, the sector");
    assert_eq!(of(2), places[2]);
    assert_eq!(of(3), 0, "nothing above it is a sector");
    assert_eq!(sector_of(Address::new(0), SECTORS), 0);
}

/// A ship another PC decides for has one of its turns, and no two ships' turns all in the same round.
#[test]
fn a_ship_far_away_has_one_of_so_many_turns() {
    for one_of in 2..=3 {
        let mut flying = [0u32; 3];
        for key in 1..=4_000u64 {
            let turns: Vec<_> = (100..100 + one_of).filter(|&round| !is_rest(key, round, one_of)).collect();
            assert_eq!(turns.len(), 1, "ship {key}, one of {one_of}");
            flying[(turns[0] % one_of) as usize] += 1;
        }
        let each = 4_000 / one_of as u32;
        assert!(flying[..one_of as usize].iter().all(|&ships| ships > each * 3 / 4 && ships < each * 5 / 4));
    }
}

/// Ships whose turn is in the same step of twelve rest in different rounds, too.
#[test]
fn the_ships_of_one_step_are_spread_over_the_rounds() {
    let step = |key: u64| lockstep::mix(key) % 12;
    let ships: Vec<u64> = (1..=12_000).filter(|&key| step(key) == 5).collect();
    let flies = ships.iter().filter(|&&key| !is_rest(key, 7, 3)).count();
    assert!(flies > ships.len() / 4 && flies < ships.len() * 2 / 5, "{flies} of {}", ships.len());
}

#[test]
fn the_switch_is_two_or_three_or_off() {
    for (text, one_of) in [("", 0), ("0", 0), ("1", 0), ("2", 2), ("3", 3), ("4", 0), ("33", 0), ("x", 0)] {
        assert_eq!(super::paused::one_of(text.as_bytes()), one_of, "{text}");
    }
}

/// A ship whose way point ends before its next turn does not rest; one without an end, or far from it, does.
#[test]
fn a_way_point_that_ends_soon_is_flown_to() {
    for one_of in [2, 3] {
        assert!(ends_before(100.0, 100.0, one_of), "it is over now");
        assert!(ends_before(103.9, 100.0, one_of), "before the next turn");
        assert!(!ends_before(109.0, 100.0, one_of), "long behind it");
        assert!(!ends_before(-1.0, 100.0, one_of), "it has no end");
    }
}

/// A far ship in a step that is not its own may sleep, whatever X4 does with it then; not one that stays as it is, for its banks
/// change places all the same.
#[test]
fn a_ship_that_stays_as_it_is_does_not_sleep() {
    assert_eq!([0, 1, HELD].map(|cheap| may_sleep(true, cheap)), [true, true, false]);
    assert_eq!([0, 1, HELD].map(|cheap| may_sleep(false, cheap)), [false; 3], "it is its turn");
}
