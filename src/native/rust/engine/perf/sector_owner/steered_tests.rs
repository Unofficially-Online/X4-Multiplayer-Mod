//! Tests of what is kept of the near ships.
extern crate std;
use std::vec::Vec;

use x4::data::{navigation_agent, pathing_state};

use super::gives_way::FOLLOWED;
use super::steered::{
    SHIPS, Word, bytes, chosen, due, due_told, in_point, joined, kind_of, marks, put, said, turned,
};

/// The ships stand in the order of their keys, each once, and the highest falls out when there is no room.
#[test]
fn the_lowest_keys_stay_in_order() {
    let mut keys = [0; SHIPS];
    [9, 3, 7, 3, 9, 1].into_iter().for_each(|key| put(&mut keys, key));
    assert_eq!(keys[..5], [1, 3, 7, 9, 0]);
    (10..100).rev().for_each(|key| put(&mut keys, key));
    assert_eq!([keys[0], keys[3], keys[4], keys[SHIPS - 1]], [1, 9, 10, 9 + SHIPS as u64 - 4]);
    put(&mut keys, 500);
    assert_eq!(keys[SHIPS - 1], 9 + SHIPS as u64 - 4);
}

/// X4 leaves the last byte of a point's marks as it was: two PCs have the same word all the same.
#[test]
fn the_byte_x4_leaves_is_no_mark() {
    assert_eq!([marks(0x3f00_0000_0000_0001), marks(0x010_1000_0001)], [1, 0x010_1000_0001]);
}

/// Ship n has the byte n of a line.
#[test]
fn a_byte_for_each_ship() {
    let mut numbers = [0; SHIPS];
    (numbers[0], numbers[9], numbers[63]) = (0x1ff, 0x22, 0x33);
    assert_eq!(bytes(&numbers), [0xff, 0x2200, 0, 0, 0, 0, 0, 0x33 << 56]);
}

/// What the Agent has twice is read with the bank first that X4 reads, all else where it is.
#[test]
fn the_bank_that_is_read_comes_first() {
    let from = navigation_agent::STATE_BANKS;
    let one = pathing_state::BANK_SIZE as usize;
    for at in [0, from, from + one, navigation_agent::FORMATION_BANKS + 8] {
        assert_eq!(turned(at, 0), at);
    }
    assert_eq!(
        [from, from + one, from + 2 * one - 8].map(|at| turned(at, 1)),
        [from + one, from, from + one - 8]
    );
    let second = navigation_agent::FORMATION_BANKS;
    assert_eq!(
        [second + 8, second + 0x60, from - 8].map(|at| turned(at, 1)),
        [second + 0x68, second, from - 8]
    );
    let way = navigation_agent::TRANSITIONS;
    assert_eq!([way, way + 0x18, way + 0x20].map(|at| turned(at, 1)), [way + 0x10, way + 8, way + 0x20]);
}

/// An address says nothing, a runtime ID says whose it is, and two numbers stay but for the sign of a zero.
#[test]
fn a_word_is_the_same_on_every_pc() {
    let of = |word| said(word, |runtime| (runtime == 0x1234_5678).then_some(77));
    assert_eq!([0x7ff6_1234_5678, 0x0215_0000_0010, 0x1234_5678].map(of), [1, 1, 77]);
    assert_eq!(
        [0, 5, 0x3f80_0000, 0x3f80_0000_4000_0000].map(of),
        [0, 5, 0x3f80_0000, 0x3f80_0000_4000_0000]
    );
    assert_eq!([0x8000_0000, 0x8000_0000_3f80_0000].map(of), [0, 0x3f80_0000]);
}

/// Runtime IDs go by their objects' keys, in both banks; what is each PC's own is left out, and its neighbours are not.
#[test]
fn a_word_goes_by_what_it_is() {
    let bank = navigation_agent::STATE_BANKS + pathing_state::REFERENCES;
    let other = bank + pathing_state::BANK_SIZE as usize;
    let ways = navigation_agent::TRANSITIONS;
    let kinds = |at: &[usize]| at.iter().map(|&at| kind_of(at)).collect::<Vec<_>>();
    assert_eq!(kinds(&[bank, bank + 8, other, other + 8, ways, ways + 0x10]), [Word::Name; 6]);
    assert_eq!(kinds(&[ways + 8, ways + 0x18]), [Word::Own; 2]);
    let path = navigation_agent::PATH_FIRST;
    assert_eq!(kinds(&[path, path + 0x28]), [Word::Own; 2]);
    assert_eq!(kinds(&[path - 8, path + 0x30, bank - 8, bank + 16, ways - 8, ways + 0x20]), [Word::Said; 6]);
}

/// The time of a probe says something only while it is on and that time is still to come.
#[test]
fn a_probe_that_is_over_has_no_time() {
    let told = |due, is_on, now| due_told(due, is_on, now) != 0;
    assert_eq!([told(9.0, true, Some(8.0)), told(9.0, true, None)], [true; 2]);
    assert_eq!(
        [told(9.0, false, Some(8.0)), told(9.0, true, Some(9.0)), told(7.0, true, Some(8.0))],
        [false; 3]
    );
}

/// A runtime ID in a point goes by its object's key, one without a key is 1, and what is no such number stays.
#[test]
fn a_point_names_its_object() {
    let of = |word| in_point(word, |runtime| (runtime == 0x1e_da7a).then_some(77));
    assert_eq!([0x1e_da7a, 0x1e_da7b, 5, 0x3f80_0000_4000_0000].map(of), [77, 1, 5, 0x3f80_0000_4000_0000]);
}

/// Each step goes into the log once, some at a time, and none that is no longer kept.
#[test]
fn every_step_is_told_once() {
    assert_eq!(due([0, 0], 500), None);
    assert_eq!(due([100, 300], 200), Some([100, 103]));
    assert_eq!([due([199, 300], 200), due([201, 300], 200)], [Some([199, 200]), None]);
    assert_eq!(due([100, 300], 400), Some([145, 148]));
    assert_eq!(joined([0, 0], [100, 200], 0), [100, 200]);
    assert_eq!(joined([150, 200], [120, 180], 149), [150, 200], "those up to 149 are in the log");
    assert_eq!(joined([201, 200], [160, 260], 200), [201, 260]);
    assert_eq!(joined([201, 200], [100, 150], 200), [201, 150], "nothing new");
}

/// With more ships near than there is room for the last ones have their place, too: those made in the game.
#[test]
fn ships_made_in_the_game_are_among_them() {
    let near = |ships: u64| core::array::from_fn::<u64, FOLLOWED, _>(|at| (1..=ships).nth(at).unwrap_or(0));
    let [half, all] = [SHIPS as u64 / 2, SHIPS as u64];
    assert_eq!(chosen(&near(3))[..4], [1, 2, 3, 0]);
    assert_eq!(chosen(&near(all)), core::array::from_fn(|at| at as u64 + 1));
    let [first, last] = [chosen(&near(all + 1)), chosen(&near(FOLLOWED as u64))];
    assert_eq!([first[SHIPS / 2 - 1], first[SHIPS / 2], first[SHIPS - 1]], [half, half + 2, all + 1]);
    assert_eq!([last[SHIPS / 2 - 1], last[SHIPS - 1]], [half, FOLLOWED as u64]);
}
