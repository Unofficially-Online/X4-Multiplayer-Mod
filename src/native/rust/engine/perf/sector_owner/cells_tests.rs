//! Tests of the order in which the cells of rock fields are filled.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::Address;

use super::cells::{Level, arrange, keep};

/// Words from one cell to the next, as X4 has them (0x920 bytes).
const CELL: usize = 0x920 / 8;
/// And from a cell's begin to what is in it.
const ZONE: usize = 0x8e0 / 8;

/// A store with cells of one size at these places, for the cluster.
struct Store {
    cells: Vec<u64>,
    level: Box<[u64; 8]>,
    head: Box<[u64; 16]>,
}

impl Store {
    fn new(cluster: u64, size: i32, at: &[[i32; 3]]) -> Self {
        let mut cells = std::vec![0u64; at.len() * CELL];
        for (own, [x, y, z]) in cells.chunks_exact_mut(CELL).zip(at) {
            own[0] = u64::from(x.cast_unsigned()) | u64::from(y.cast_unsigned()) << 32;
            own[1] = z.cast_unsigned().into();
            own[ZONE] = 1;
        }
        let (mut level, mut head) = (Box::new([0; 8]), Box::new([0; 16]));
        level[4] = size.cast_unsigned().into();
        level[5] = cells.as_ptr() as u64;
        level[6] = level[5] + (cells.len() * 8) as u64;
        head[0x58 / 8] = cluster;
        Self { cells, level, head }
    }

    fn address(&self) -> Address {
        Address::new(self.head.as_ptr() as usize)
    }

    fn level(&self, at: usize) -> Level {
        Level::at(Address::new(self.level.as_ptr() as usize), self.address(), at)
    }

    fn cell(&self, at: usize) -> usize {
        self.cells[at * CELL..].as_ptr() as usize
    }

    /// There is nothing in this cell any longer.
    fn empties(&mut self, at: usize) {
        self.cells[at * CELL + ZONE] = 0;
    }

    /// Its list is this one, put in order.
    fn arranged(&mut self, list: &[usize], all: &[Level]) -> Vec<usize> {
        let list = list.to_vec();
        self.head[0x40 / 8] = list.as_ptr() as u64;
        self.head[0x48 / 8] = self.head[0x40 / 8] + (list.len() * 8) as u64;
        arrange(self.address(), all);
        let bytes = self.head[0x48 / 8] - self.head[0x40 / 8];
        list[..bytes as usize / 8].to_vec()
    }
}

/// Two PCs have the same cells of two clusters in view, one PC the second player's in X4's own store and the other in the
/// further one, and each came by them in its own order: both lists name the same places in the same order.
#[test]
fn the_same_cells_are_in_one_order_on_every_pc() {
    let (near, far) = ([[1, 0, -2], [0, 0, 5], [-1, 7, 0]], [[0, 0, 5], [-1, 7, 0]]);
    let places = |swapped: bool, order: [usize; 5]| {
        let mut own = Store::new(if swapped { 9 } else { 4 }, 2, if swapped { &far } else { &near });
        let other = Store::new(if swapped { 4 } else { 9 }, 2, if swapped { &near } else { &far });
        let all = [own.level(0), other.level(1)];
        let (first, second) = if swapped { (&other, &own) } else { (&own, &other) };
        let cells = [first.cell(0), first.cell(1), first.cell(2), second.cell(0), second.cell(1)];
        let list = own.arranged(&order.map(|at| cells[at]), &all);
        list.iter().map(|cell| cells.iter().position(|own| own == cell)).collect::<Vec<_>>()
    };
    let right = [2, 1, 0, 4, 3].map(Some);
    for order in [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [3, 0, 4, 2, 1], [2, 1, 0, 4, 3]] {
        assert_eq!(places(false, order), right);
        assert_eq!(places(true, order), right);
    }
}

/// Of one cluster the smaller cells come first, and a cell that no store has goes last. An empty list stays empty.
#[test]
fn sizes_are_apart_and_strangers_go_last() {
    let mut own = Store::new(4, 3, &[[0, 0, 0], [1, 1, 1]]);
    let small = Store::new(4, 1, &[[5, 5, 5]]);
    let strange = Store::new(1, 1, &[[0, 0, 0]]);
    let all = [own.level(0), small.level(0)];
    let [zero, one] = [0, 1].map(|at| own.cell(at));
    let list = own.arranged(&[strange.cell(0), one, small.cell(0), zero], &all);
    assert_eq!(list, [small.cell(0), zero, one, strange.cell(0)]);
    assert!(own.arranged(&[], &all).is_empty());
}

/// X4 has emptied the store of a player who went away, and has left its cells on the list: they go. One that has something in
/// it again was put there once more: it stays once. The others stay as they are.
#[test]
fn a_cell_stands_there_once_and_only_with_something_in_it() {
    let mut own = Store::new(4, 1, &[[0, 0, 0], [1, 1, 1]]);
    let mut other = Store::new(9, 1, &[[0, 0, 0], [2, 2, 2], [3, 3, 3]]);
    other.empties(1);
    let all = [own.level(0), other.level(1)];
    let [zero, one] = [0, 1].map(|at| own.cell(at));
    let [first, gone, last] = [0, 1, 2].map(|at| other.cell(at));
    let list = own.arranged(&[last, gone, first, zero, one, first, last, gone], &all);
    assert_eq!(list, [zero, one, first, last]);
    assert_eq!(own.arranged(&[zero, one, first, last], &all), [zero, one, first, last]);
    assert!(own.arranged(&[gone], &all).is_empty());
}

/// Those that stay keep their order, and their number is told.
#[test]
fn what_stays_moves_to_the_begin() {
    let mut list = [5, 0, 7, 7, 0, 1];
    assert_eq!(keep(&mut list, |cell| cell != 0), 4);
    assert_eq!(list[..4], [5, 7, 7, 1]);
    assert_eq!(keep(&mut [], |_| true), 0);
}
