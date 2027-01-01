//! What a ship's flight keeps on each PC for itself, with an Agent, a bank and a controller of our own.
extern crate std;

use std::boxed::Box;

use x4::Address;

use super::kept::{able_since, goes_nowhere_else, is_able_alike, keeps, plain, sum_of, tops, unmade, ways};

/// Words of an Agent up to the end of that list.
const AGENT: usize = 0x6a8 / 8;
/// Its first (+0x698) and its count (+0x6a0), as words.
const LIST: [usize; 2] = [0x698 / 8, 0x6a0 / 8];

/// The list ends as X4 leaves an empty one, and nothing beside it changes.
#[test]
fn a_ship_has_no_space_left_to_change_into() {
    let mut own = Box::new([7u64; AGENT]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    assert!(goes_nowhere_else(agent), "it had seven");
    assert!(!goes_nowhere_else(agent), "none is left");
    let word = |at: usize| agent.offset(at * 8).load_plain::<u64>();
    assert_eq!(LIST.map(word), [0, 0]);
    assert!((0..LIST[0]).all(|at| word(at) == 7), "its room and all before it are X4's");
}

/// Only the rows asked for are the bank's, and the fourth number of a row stays.
#[test]
fn the_kept_speed_is_the_banks() {
    let bank: [u32; 24] = core::array::from_fn(|i| 100 + i as u32);
    let mut kept = [5u32; 24];
    let at = Address::new(kept.as_mut_ptr() as usize);
    let bank = Address::new(bank.as_ptr() as usize);
    let word = |i: usize| at.offset(i * 4).load_plain::<u32>();
    let before = sum_of(1, at);
    assert!(keeps(at, bank, 4..6));
    assert!((0..16).all(|i| word(i) == 5), "the place and the rotation are of another space");
    assert!((16..24).all(|i| word(i) == if i % 4 == 3 { 5 } else { 100 + i as u32 }));
    assert!(!keeps(at, bank, 4..6), "it is the same already");
    assert!(sum_of(1, at) != before && sum_of(1, at) != sum_of(2, at));
    assert!(keeps(at, bank, 0..4));
    assert!((0..24).all(|i| word(i) == if i % 4 == 3 { 5 } else { 100 + i as u32 }));
}

/// How fast a ship can be is what the latest of its three parameters say, wherever these are, and nothing beside it changes.
#[test]
fn the_top_speed_is_that_of_the_latest_parameters() {
    let mut own = Box::new([0u32; 0x4e0 / 4]);
    let mut ship = Box::new([5u32; 0x3c0 / 4]);
    let (agent, at) = (Address::new(own.as_mut_ptr() as usize), Address::new(ship.as_mut_ptr() as usize));
    let word = |own: usize| at.offset(own).load_plain::<u32>();
    for (slot, made_at) in [(0, 10.0f64), (0x1a0, 30.0), (0x340, 20.0)] {
        agent.offset(slot).store_plain::<u32>(slot as u32 + 1);
        agent.offset(slot + 0x24).store_plain::<u32>(slot as u32 + 2);
        agent.offset(slot + 0x178).store_plain::<f64>(made_at);
    }
    assert!(tops(at, agent));
    assert_eq!([word(0x3ac), word(0x3b4)], [0x1a2, 0x1a1]);
    assert_eq!([word(0x3a8), word(0x3b0), word(0x3b8)], [5; 3]);
    assert!(!tops(at, agent), "it is the same already");
    agent.offset(0x340 + 0x178).store_plain::<f64>(40.0);
    assert!(tops(at, agent));
    assert_eq!([word(0x3ac), word(0x3b4)], [0x342, 0x341]);
}

/// How fast a ship is without boost or travel (`PLAIN`) is updated in place, and nothing beside it changes.
#[test]
fn the_plain_speed_is_updated_without_touching_tops() {
    let mut ship = Box::new([5u32; 0x3c0 / 4]);
    let at = Address::new(ship.as_mut_ptr() as usize);
    let word = |own: usize| at.offset(own).load_plain::<u32>();
    assert!(plain(at, [0x42, 0x43]));
    assert_eq!([word(0x3b0), word(0x3b8)], [0x42, 0x43]);
    assert_eq!([word(0x3a8), word(0x3ac), word(0x3b4)], [5; 3]);
    assert!(!plain(at, [0x42, 0x43]), "it is the same already");
    assert!(plain(at, [0x42, 0x44]), "only acceleration changed");
    assert_eq!([word(0x3b0), word(0x3b8)], [0x42, 0x44]);
}

/// The latest parameters stand in all three places, as far as X4 copies them, and nothing beside them changes.
#[test]
fn all_three_places_say_what_the_latest_does() {
    let mut own = Box::new([7u32; 0x500 / 4]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let words = |slot: usize| (slot..slot + 0x19c).step_by(4);
    for (slot, made_at) in [(0, 10.0f64), (0x1a0, 30.0), (0x340, 20.0)] {
        words(slot).for_each(|at| agent.offset(at).store_plain::<u32>(at as u32));
        agent.offset(slot + 0x178).store_plain::<f64>(made_at);
    }
    let at_first = able_since(agent);
    assert!(is_able_alike(agent), "two had others");
    assert_eq!((at_first, able_since(agent)), (30.0, 30.0));
    let word = |at: usize| agent.offset(at).load_plain::<u32>();
    for slot in [0, 0x340] {
        assert!(words(slot).zip(words(0x1a0)).all(|(at, from)| word(at) == word(from)));
    }
    assert_eq!([word(0x10), word(0x1b0), word(0x350)], [0x1b0; 3]);
    assert_eq!([word(0x19c), word(0x33c), word(0x4dc)], [7; 3]);
    assert!(!is_able_alike(agent), "they are the same already");
}

/// What X4 has just worked out into one of the two that take turns goes: it says what the later of the other two places says, and
/// they say what they said. One that never had any keeps what it got.
#[test]
fn what_was_just_worked_out_is_undone() {
    let mut own = Box::new([7u32; 0x500 / 4]);
    let agent = Address::new(own.as_mut_ptr() as usize);
    let words = |slot: usize| (slot..slot + 0x19c).step_by(4);
    let word = |at: usize| agent.offset(at).load_plain::<u32>();
    let made = |all: [f64; 3]| {
        for (slot, made_at) in [0, 0x1a0, 0x340].into_iter().zip(all) {
            words(slot).for_each(|at| agent.offset(at).store_plain::<u32>(at as u32));
            agent.offset(slot + 0x178).store_plain::<f64>(made_at);
        }
    };
    let is_as = |to: usize, from: usize| words(to).zip(words(from)).all(|(to, from)| word(to) == word(from));
    for (wrote, all, from) in [
        (0, [90.0, 30.0, 30.0], 0x340),
        (0, [90.0, 30.0, 20.0], 0x1a0),
        (1, [10.0, 90.0, 30.0], 0x340),
        (1, [30.0, 90.0, 10.0], 0),
    ] {
        made(all);
        assert!(unmade(agent, wrote));
        assert!(is_as(wrote * 0x1a0, from), "{wrote} {all:?}");
        assert_eq!(able_since(agent), 30.0);
        let left = 0x1a0 - wrote * 0x1a0;
        assert_eq!([word(left), word(0x340), word(0x344)], [left as u32, 0x340, 0x344], "what they said");
        assert!(!unmade(agent, wrote), "it is the same already");
    }
    made([90.0, 0.0, 0.0]);
    assert!(!unmade(agent, 0));
    assert_eq!((able_since(agent), word(4)), (90.0, 4));
    assert_eq!([word(0x19c), word(0x33c), word(0x4dc)], [7; 3]);
}

/// Whether a ship flies round others is what its first waypoint says, or without one it itself, in both banks, whatever one of
/// them kept from the time before; and nothing beside it changes.
#[test]
fn both_banks_fly_round_others_as_the_way_says() {
    const BANKS: [usize; 2] = [0xad0, 0xad0 + 0x1a0];
    let mut own = Box::new([0u64; 0xf90 / 8]);
    let mut point = [9u8; 0x90];
    let agent = Address::new(own.as_mut_ptr() as usize);
    let says = |bank: usize| agent.offset(bank + 0x15b).load_plain::<u32>().to_le_bytes();
    agent.offset(0xf74).store_plain::<u8>(1);
    agent.offset(BANKS[1] + 0x15b).store_plain::<u32>(u32::from_le_bytes([7, 1, 0, 7]));
    assert_eq!(ways(agent), Some(([1, 0], true)), "one bank had it, the other had not");
    assert_eq!(BANKS.map(says), [[0, 1, 0, 0], [7, 1, 0, 7]]);
    assert_eq!(ways(agent), Some(([1, 0], false)), "it is the same already");
    point[0x75] = 0;
    point[0x76] = 1;
    let first = point.as_ptr() as usize;
    agent.offset(0x6a8).store_plain::<usize>(first);
    agent.offset(0x6b0).store_plain::<usize>(first + 0x90);
    assert_eq!(ways(agent), Some(([0, 1], true)));
    assert_eq!(BANKS.map(says), [[0, 0, 1, 0], [7, 0, 1, 7]]);
}
