//! Tests of how hard a ship is to hit.
use x4::{Address, Cell};

use super::how_hard::{NEW, begins, of, sum_of};
use crate::session::join::join_world::views_weapons::{EVADE_AT, EVADE_VALUE};

/// Words of a ship up to the time its number ran down last.
const WORDS: usize = EVADE_AT / 8 + 1;

/// A ship as X4 has it.
struct Ship([Cell<u64>; WORDS]);

impl Ship {
    /// As X4 makes one: no gun ever aimed at it.
    fn new() -> Self {
        let own = Self([const { Cell::new(0) }; WORDS]);
        own.has(NEW, -1.0);
        own
    }

    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }

    fn has(&self, number: f32, since: f64) {
        self.at().offset(EVADE_VALUE).store_plain::<f32>(number);
        self.at().offset(EVADE_AT).store_plain::<f64>(since);
    }
}

/// THE FAULT: the key for flares lifts the number on both PCs, guns ask at the owner alone. The sum says so.
#[test]
fn a_number_that_ran_down_on_one_pc_alone_is_seen() {
    let (owners, copy) = (Ship::new(), Ship::new());
    let sum = |own: &Ship| {
        let (number, since) = of(own.at());
        sum_of(0x92dab, number, since)
    };
    assert_eq!(sum(&owners), sum(&copy));
    [&owners, &copy].into_iter().for_each(|own| own.has(7.0, -1.0));
    assert_eq!(sum(&owners), sum(&copy), "the key, on every PC");
    owners.has(1.0, 5063.5);
    assert_ne!(sum(&owners), sum(&copy));
    owners.has(7.0, 5063.5);
    assert_ne!(sum(&owners), sum(&copy), "as hard to hit, and it runs down from another time on");
}

/// So it begins anew on both, whatever each has: as a new ship's, and it runs down from the same time on.
#[test]
fn it_begins_anew_on_every_pc() {
    let (owners, copy, never) = (Ship::new(), Ship::new(), Ship::new());
    owners.has(1.25, 5063.5);
    copy.has(7.0, -1.0);
    [&owners, &copy, &never].into_iter().for_each(|own| begins(own.at(), 5071.25));
    assert_eq!([of(owners.at()), of(copy.at()), of(never.at())], [(NEW, 5071.25); 3]);
}

/// Whose number it is counts, not the order.
#[test]
fn two_ships_do_not_stand_for_each_other() {
    assert_ne!(
        sum_of(1, 7.0, 3.0).wrapping_add(sum_of(2, 1.0, 3.0)),
        sum_of(1, 1.0, 3.0).wrapping_add(sum_of(2, 7.0, 3.0))
    );
}
