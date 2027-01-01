//! Tests of the second map of a sector that players' ships explore. X4's own search no test without a game shows.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::explored::{Bounds, Cells, SECTORS, Tree, next_place, read, stand_in, tell};
use super::records::{CELLS, DOORS, EXPLORES};

/// A word of cells as a record has it: its place, and the cells.
type Word = (u64, u64);

/// Each of the two words has one door, and makes nothing with a number of this PC's own.
#[test]
fn both_words_have_a_door() {
    for kind in [EXPLORES, CELLS] {
        let mut doors = DOORS.iter().filter(|door| (door.first..=door.last).contains(&kind));
        assert!(doors.next().is_some_and(|door| !door.own_numbers));
        assert!(doors.next().is_none());
    }
}

/// What a tree covers goes into one number and comes back, with cells below zero, too.
#[test]
fn bounds_come_back_out_of_a_record() {
    for (low, is_last, words) in [([-147, -90], true, 3), ([0, 5], false, 0), ([-1, 255], true, 1)] {
        let own = Bounds { deep: 9, low };
        assert_eq!(Bounds::unpacked(own.packed(is_last, words)), (own, is_last, words));
    }
    assert_eq!([0, 1, 7, 10].map(|deep| Bounds { deep, low: [0; 2] }.width()), [0, 1, 64, 512]);
}

/// Cells as a radar marks them: two round places, one over the edge of the words, and a lone cell.
fn marked(cells: &Cells) {
    for (middle, far) in [([-20, -9], 11), ([3, 14], 7)] {
        for [x, y] in (-far..=far).flat_map(|y| (-far..=far).map(move |x| [x, y])) {
            if x * x + y * y <= far * far {
                cells.add_square([middle[0] + x, middle[1] + y], 1);
            }
        }
    }
    cells.add_square([31, -32], 1);
}

/// Whether the cell `at` is known, as X4 looks it up in its tree (0x905ce0).
fn x4s_answer(first: u64, bounds: Bounds, at: [i32; 2]) -> bool {
    let mut square = Address::new(first as usize);
    let (mut low, mut half) = (bounds.low, bounds.width() / 2);
    loop {
        let part = |place: usize| Address::new(square.offset(place).load_plain::<usize>());
        if part(8).is_null() {
            return square.load_plain::<u8>() != 0;
        }
        let is_far = [0, 1].map(|i| at[i] >= low[i] + half);
        square = part(match is_far {
            [false, true] => 8,
            [true, true] => 0x10,
            [false, false] => 0x18,
            [true, false] => 0x20,
        });
        low = [0, 1].map(|i| if is_far[i] { low[i] + half } else { low[i] });
        half /= 2;
    }
}

/// X4 finds in the tree made here each cell as it was told, whatever the lowest cell is, and what reads X4's tree reads it back.
#[test]
fn x4_finds_every_cell_in_the_tree() {
    static TREE: Tree = Tree::new();
    let cells = Cells::new();
    marked(&cells);
    for bounds in [Bounds { deep: 7, low: [-32, -33] }, Bounds { deep: 10, low: [-147, -403] }] {
        let first = TREE.of(&cells, bounds).expect("there is room");
        let edge = bounds.width();
        let all = (0..edge).flat_map(|y| (0..edge).map(move |x| [bounds.low[0] + x, bounds.low[1] + y]));
        assert!(all.clone().any(|at| cells.has(at)));
        assert!(all.clone().all(|at| x4s_answer(first, bounds, at) == cells.has(at)));
        let back = Cells::new();
        read(Address::new(first as usize), bounds.low, edge, &back);
        assert!(all.clone().all(|at| back.has(at) == cells.has(at)));
    }
}

/// A square is known cell by cell, over the edges of words and of the map, and nothing beside it.
#[test]
fn a_square_is_known_to_its_last_cell() {
    for (low, width) in [([-3, 6], 1), ([-8, 0], 8), ([-13, -9], 21), ([250, 249], 32)] {
        let cells = Cells::new();
        cells.add_square(low, width);
        let inside = |at: i32, low: i32| (low..low + width).contains(&at);
        let all = (-3..width + 3).flat_map(|y| (-3..width + 3).map(move |x| [low[0] + x, low[1] + y]));
        for at in all {
            assert_eq!(cells.has(at), inside(at[0], low[0]) && inside(at[1], low[1]), "{at:?}");
        }
        assert_eq!((0..64 * 64).map(|at| cells.word(at).count_ones()).sum::<u32>(), (width * width) as u32);
    }
}

/// Nothing covered is no tree; all known is one square, and the search finds nothing.
#[test]
fn a_map_without_gaps_is_one_square() {
    static TREE: Tree = Tree::new();
    let cells = Cells::new();
    assert_eq!(TREE.of(&cells, Bounds::default()), Some(0));
    let bounds = Bounds { deep: 6, low: [-5, -11] };
    cells.add_square(bounds.low, bounds.width());
    let first = Address::new(TREE.of(&cells, bounds).expect("there is room") as usize);
    assert_eq!((first.load_plain::<u8>(), first.offset(8).load_plain::<u64>()), (1, 0));
}

/// X4 finds the sector's tree in what stands for its worker, whichever of the two maps it reads.
#[test]
fn x4_finds_the_tree_in_the_stand_in() {
    let worker = Address::new(stand_in(0x0012_e236, 0x4000, Bounds { deep: 7, low: [-32, -33] }));
    for map in 0..2 {
        let node = Address::new(worker.offset(0x69d0 + map * 0x40 + 8).load_plain::<usize>());
        assert_eq!(node.offset(0x20).load_plain::<u64>(), 0x0012_e236);
        assert_eq!([8, 0x10].map(|way| node.offset(way).load_plain::<u64>()), [0; 2]);
        assert_eq!(node.offset(0x28).load_plain::<u64>(), 0x4000);
        assert_eq!([0x30, 0x34, 0x38].map(|at| node.offset(at).load_plain::<i32>()), [7, -32, -33]);
    }
}

/// What `tell` sends, as (is the last, the words) for each record.
fn told(x4s: &Cells, own: &Cells, bounds: Bounds, is_told: bool, room: usize) -> Vec<(bool, Vec<Word>)> {
    let mut all = Vec::new();
    let sent = tell(x4s, own, bounds, is_told, |head, places, words| {
        if all.len() == room {
            return false;
        }
        let (covers, is_last, many) = Bounds::unpacked(head);
        assert_eq!(covers, bounds);
        all.push((is_last, (0..many).map(|i| (places >> (16 * i) & 0xffff, words[i])).collect()));
        true
    });
    assert_eq!(sent, all.len());
    all
}

/// THE FAULT: two PCs with a map of their own each, for a copy flew elsewhere. Both take what the one that tells knows, and have the
/// same; what the other one knows beyond that counts for nobody.
#[test]
fn two_pcs_have_the_map_that_was_told() {
    let (one, other) = (Cells::new(), Cells::new());
    marked(&one);
    marked(&other);
    one.add_square([20, 20], 4);
    other.add_square([-40, 20], 2);
    let bounds = Bounds { deep: 7, low: [-42, -33] };
    let maps = [Cells::new(), Cells::new()];
    let records = told(&one, &maps[0], bounds, false, 99);
    for map in &maps {
        records.iter().flat_map(|(_, words)| words).for_each(|&(at, word)| map.add(at as usize, word));
        assert!((0..64 * 64).all(|at| map.word(at) == one.word(at)));
    }
    assert!(!maps[1].has([-40, 20]) && other.has([-40, 20]));
    assert_eq!(records.iter().position(|(is_last, _)| *is_last), Some(records.len() - 1));
    // Nothing is new: nothing more is told.
    assert!(told(&one, &maps[0], bounds, true, 99).is_empty());
}

/// A sector of which X4 knows nothing yet is told once, so that it stops being blank; and what finds no room comes with the next look.
#[test]
fn an_empty_map_is_told_and_a_full_way_waits() {
    let (x4s, own) = (Cells::new(), Cells::new());
    assert_eq!(told(&x4s, &own, Bounds::default(), false, 99), [(true, Vec::new())]);
    (0..40).for_each(|at| x4s.add(at * 7, 1));
    let bounds = Bounds { deep: 10, low: [-256; 2] };
    let first = told(&x4s, &own, bounds, false, 2);
    assert_eq!(
        first.iter().map(|(is_last, words)| (*is_last, words.len())).collect::<Vec<_>>(),
        [(false, 3); 2]
    );
    first.iter().flat_map(|(_, words)| words).for_each(|&(at, word)| own.add(at as usize, word));
    let rest = told(&x4s, &own, bounds, false, 99);
    assert_eq!(rest.iter().map(|(_, words)| words.len()).sum::<usize>(), 34);
}

/// A new sector gets a free place, or that of the one nobody has asked for the longest: the same on every PC.
#[test]
fn the_sector_asked_for_least_lately_makes_room() {
    assert_eq!(next_place([Some(5), None, None].into_iter()), 1);
    assert_eq!(next_place([Some(5), Some(3), Some(3)].into_iter()), 1);
    assert_eq!(next_place((0..SECTORS as u64).map(|at| Some(99 - at))), SECTORS - 1);
}
