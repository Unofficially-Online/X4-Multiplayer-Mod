//! What a ship could not do, on the PCs of the others.
extern crate std;
use std::vec;

use x4::Address;

use super::failed::{CODE, bit, go, goes, held, kept};
use super::values::Reader;
use super::{jams, menus_told, spoken, talk_lines};

/// Where a ship has its lines: the first, the end and the end of their room.
const LINES: usize = 0x4c8 / size_of::<u64>();
/// A line: its number, and that of its order.
const LINE: [usize; 2] = [1, 3];

/// News without a whole line write none, and their first word is no other's.
#[test]
fn half_a_line_is_none() {
    for length in [0, 8, 16, 24, 30] {
        assert!(go(1, Reader(&vec![7u8; length])).is_none(), "{length}");
    }
    let others = [jams::CODE, menus_told::CODE, spoken::CODE, talk_lines::CODE];
    assert!(others.into_iter().all(|other| other != CODE));
}

/// A copy lets go of the lines its owner has no longer, and of no others; one whose number has no bit stays.
#[test]
fn the_owner_says_which_lines_stand() {
    let owner = bit(1) | bit(3);
    let stay = [1, 2, 3, 63, 64, 1000].map(|number| !goes(number, owner));
    assert_eq!(stay, [true, false, true, false, true, true]);
}

/// The orders of a copy are made anew, and X4 finds no lines meanwhile; then the ship has them all again, tied to no order.
#[test]
fn the_lines_outlast_the_orders() {
    let mut lines = [[0u64; 9]; 2];
    for (line, number) in lines.iter_mut().zip([1, 3]) {
        line[LINE[0]] = number;
        line[LINE[1]] = 70 + number;
    }
    let list = lines.each_mut().map(|line| line.as_mut_ptr().expose_provenance());
    let first = list.as_ptr().expose_provenance();
    let mut ship = vec![0u64; LINES + 3];
    for (place, at) in ship[LINES..].iter_mut().zip([first, first + size_of_val(&list), first + 64]) {
        *place = at as u64;
    }
    let own = Address::new(ship.as_mut_ptr().expose_provenance());
    let all = bit(1) | bit(3);
    assert_eq!(held(own), all);
    assert_eq!(kept(own, all, || held(own)), 0);
    assert_eq!(held(own), all);
    let ties = list.map(|line| Address::new(line).offset(LINE[1] * size_of::<u64>()).load_plain::<u64>());
    assert_eq!(ties, [0; 2]);
}
