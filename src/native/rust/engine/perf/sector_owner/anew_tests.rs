//! What an autopilot keeps of what is around its ship: gone, and the number that has to be the same on every PC.
use x4::Address;
use x4::data::navigation_controller;

use super::anew::{RESTS, WAITS, clears, looks_at, sum, works_out};
use super::poses::POSED;

/// Bytes of a probe's block, as words.
const BLOCK: usize = 0x3f0 / 8;

/// Two PCs whose rays had hit other things, at other times, have the same block behind it; the directions of the rays, which
/// lie between, stay, and so does the time of a probe that is off.
#[test]
fn two_whose_rays_hit_others_go_on_alike() {
    let after = |hit: u64, due: f64, on: u64| {
        let mut block = [0u64; BLOCK];
        block[0x50 / 8..0x290 / 8].fill(hit);
        block[0x290 / 8..0x3b0 / 8].fill(77);
        block[0x3b0 / 8..0x3e0 / 8].fill(hit);
        block[0x3e0 / 8] = due.to_bits();
        block[0x3e8 / 8] = on;
        let found = clears(Address::new(block.as_mut_ptr() as usize), 40.0);
        (block, found)
    };
    let (one, had) = after(11, 40.5, 1);
    let (two, had_none) = after(0, 41.25, 1);
    assert_eq!((had, had_none), ((true, true), (true, false)));
    assert_eq!(one, two);
    assert!(one[0x290 / 8..0x3b0 / 8].iter().all(|&word| word == 77), "where the rays go");
    assert_eq!(f64::from_bits(one[0x3e0 / 8]), 40.0, "both look in the next step");
    let (off, found) = after(11, 40.5, 0);
    assert_eq!((found, f64::from_bits(off[0x3e0 / 8])), ((false, true), 40.5));
}

/// A ship that is flown on at once by steps that are gone sees nothing in them: its probe is due long after, and behind the
/// flight in the next step, whatever it had hit.
#[test]
fn a_probe_rests_while_its_ship_is_flown_on() {
    let mut block = [0u64; BLOCK];
    let at = Address::new(block.as_mut_ptr() as usize);
    block[0x50 / 8] = 5;
    block[0x3e0 / 8] = 40.5f64.to_bits();
    block[0x3e8 / 8] = 1;
    assert_eq!(clears(at, 40.0 + RESTS), (true, true));
    let due = f64::from_bits(at.offset(0x3e0).load_plain::<u64>());
    // X4 flies a ship on over so many steps at most, and gives each its own time.
    assert!(due > 40.0 + 60.0, "{due}");
    assert_eq!(at.offset(0x50).load_plain::<u64>(), 0);
    assert_eq!(clears(at, 39.98), (true, false));
    assert_eq!(f64::from_bits(at.offset(0x3e0).load_plain::<u64>()), 39.98);
}

/// A probe looks behind the step in which the last body around it is posed, and long before X4 would do it by itself; without the
/// switch it did in the next step, and there no body was posed yet.
#[test]
fn a_probe_looks_when_all_bodies_stand() {
    for step in [1.0 / 60.0, 1.0 / 30.0, 1.0 / 20.0] {
        let time = |behind: u64| 100.0 + behind as f64 * step;
        let due = looks_at(100.0, step, true);
        // Steps may grow to the longest one meanwhile: all bodies are posed by then too.
        let grown = 100.0 + step + (POSED - 1) as f64 / 20.0;
        assert!(due > time(POSED) && due > grown && due < 100.25, "{due}");
        assert!(looks_at(100.0, step, false) < 100.0);
    }
}

/// The PC that steered a ship before and the one that did not work out in the same step what it can do; one X4 does not do
/// that for keeps its time.
#[test]
fn what_two_can_do_is_worked_out_in_the_same_step() {
    let after = |due: f64, on: u8| {
        let mut own = [0u64; 0x100 / 8];
        let at = Address::new(own.as_mut_ptr() as usize);
        at.offset(navigation_controller::PARAMS_DUE).store_plain::<f64>(due);
        at.offset(navigation_controller::PARAMS_ENABLED).store_plain::<u8>(on);
        (works_out(at, 40.0), at.offset(navigation_controller::PARAMS_DUE).load_plain::<f64>())
    };
    assert_eq!((after(41.25, 1), after(7.5, 1)), ((true, 40.0), (true, 40.0)));
    assert_eq!(after(41.25, 0), (false, 41.25));
}

/// A ship that waits does not do it before a sector that is behind is level: 120 steps at the most, and as many to make up for them.
/// And it does it some time, whatever becomes of the sector.
#[test]
fn a_ship_waits_as_long_as_its_sector_can_be_behind() {
    let step = 0.025;
    let longest = super::missed::Behind { place: 0, told: 1_000, since: 1_120, pace: 2 }.levels_at() - 1_000;
    assert!(WAITS > longest as f64 * step && WAITS < 10.0, "{longest}");
}

/// Two PCs go through X4's lists in another order; a ship more, another step or a probe that is off is another number.
#[test]
fn the_sum_asks_which_ships_and_when() {
    let of = |keys: &[u64], tick: u64| keys.iter().fold(0, |before, &key| sum(before, key, true, tick));
    assert_eq!(of(&[7, 0x8000_0000_0000_0011, 9], 600), of(&[9, 7, 0x8000_0000_0000_0011], 600));
    assert_ne!(of(&[7, 9], 600), of(&[7, 9], 601));
    assert_ne!(of(&[7, 9], 600), of(&[7], 600));
    assert_ne!(sum(0, 7, true, 600), sum(0, 7, false, 600));
}

/// What a probe hit last goes in by its key and its place; a bank that hit nothing has nothing to say, wherever its old point is.
#[test]
fn a_bank_without_a_thing_is_nothing() {
    use super::anew::hit;
    assert_eq!([hit(0, [1, 2, 3]), hit(0, [0; 3])], [0, 0]);
    assert_ne!(hit(7, [1, 2, 3]), hit(8, [1, 2, 3]));
    assert_ne!(hit(7, [1, 2, 3]), hit(7, [1, 2, 4]));
}
