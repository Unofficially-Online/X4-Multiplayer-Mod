//! What the records of ore are made into, and that a store's cells are gone through as X4 has them.
extern crate std;

use std::vec;

use x4::Address;
use x4::sync::X4Lock;

use super::ores::{Lies, lies};

/// The sum of these records.
fn of(all: &[([u32; 3], u32)]) -> Lies {
    let mut own = Lies::default();
    all.iter().for_each(|&(place, ore)| own.sees(place, ore));
    own
}

/// Two PCs got their cells in another order: that is no difference.
#[test]
fn the_order_of_the_records_is_no_difference() {
    let all = [([1, 2, 3], 40), ([4, 5, 6], 50), ([7, 8, 9], 60)];
    assert_eq!(of(&all), of(&[all[2], all[0], all[1]]));
    assert_eq!(of(&all).many, 3);
}

/// THE FAULT it looks for: one record has ore on one PC alone, or another amount of it, or it lies elsewhere.
#[test]
fn a_record_with_other_ore_is_seen() {
    let all = [([1, 2, 3], 40), ([4, 5, 6], 50)];
    for other in [[([1, 2, 3], 0), ([4, 5, 6], 50)], [([1, 2, 3], 41), all[1]], [([1, 2, 4], 40), all[1]]] {
        assert_ne!(of(&all).sum, of(&other).sum);
    }
    assert_eq!(of(&[([1, 2, 3], 0)]), Lies::default());
}

/// Where `words` lie.
fn at(words: &[u64]) -> u64 {
    words.as_ptr().expose_provenance() as u64
}

/// Of two cells one is in the sector that is asked for: its record counts, the other's does not. A store without cells has none.
#[test]
fn only_the_cells_of_the_sector_count() {
    let mut store = vec![0_u64; 0x90 / 8];
    let mut cells = [vec![0_u64; 0x920 / 8], vec![0_u64; 0x920 / 8]];
    let lock = |own: &[u64], from: usize| X4Lock::at(Address::new(at(own) as usize + from)).initialize();
    lock(&store, 0x68);
    let (mut nodes, mut lists, mut records) = ([[0_u64; 7]; 2], [[0_u64; 2]; 2], [[0_u64; 20]; 2]);
    for i in 0..2 {
        lock(&cells[i], 0x8f0);
        let header = at(&cells[i]) + 0x10;
        (cells[i][3], cells[i][6]) = (at(&nodes[i]), at(&nodes[i]));
        cells[i][0x8e0 / 8] = 0x1000 + i as u64; // its zone
        (nodes[i][0], nodes[i][5]) = (header, at(&lists[i]));
        lists[i] = [at(&records[i]); 2];
        records[i][0] = at(&lists[i]);
        records[i][0x10 / 8] = 7 + i as u64; // where it lies
        records[i][0x78 / 8] = 30; // the ore
    }
    let list = [at(&cells[0]), at(&cells[1])];
    let there = Address::new(at(&store) as usize);
    let of_zone = |own: usize| move |zone: Address| zone.value() == own;
    assert_eq!(lies(there, of_zone(0x1001)), Some(Lies::default()));
    (store[8], store[9]) = (at(&list), at(&list) + 16);
    assert_eq!(lies(there, of_zone(0x1001)), Some(of(&[([8, 0, 0], 30)])));
    assert_eq!(lies(there, of_zone(0x1002)), Some(Lies::default()));
    assert_eq!(lies(there, |_| true).map(|own| own.many), Some(2));
    assert!(records[0][0] == at(&lists[0]) && nodes[1][5] == at(&lists[1]) && cells[0][3] != 0);
}
