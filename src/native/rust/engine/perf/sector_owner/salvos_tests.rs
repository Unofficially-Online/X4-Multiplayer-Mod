//! What is read of a ship's missiles and flares, and how they are over, with a ship of our own. What X4 does with them no test
//! without a game shows.
use x4::Address;
use x4::data::class_id::proposed::CONTAINER;
use x4::data::component;

use super::salvos::{ENOUGH, Has, MANY, MISSILES, THROW, THROWS, crossed, has, over};

/// So much of a ship.
const BYTES: usize = 0x680;

/// A ship as X4 keeps it: the missiles on their way, whether they are enough, and what it is about to throw.
#[repr(C, align(16))]
struct Ship([u64; BYTES / 8]);

impl Ship {
    /// With these `missiles` in its list, the byte as `is_enough` says, and the list of `throws`, 0: none.
    fn new(missiles: &[u64], is_enough: bool, throws: usize) -> Self {
        let mut own = Self([0; BYTES / 8]);
        let first = missiles.as_ptr() as usize;
        own.0[MISSILES[0] / 8] = first as u64;
        own.0[MISSILES[1] / 8] = (first + size_of_val(missiles)) as u64;
        own.0[ENOUGH / 8] = u64::from(is_enough) << (8 * (ENOUGH % 8));
        own.0[THROWS / 8] = throws as u64;
        own
    }

    fn at(&self) -> Address {
        Address::new(self.0.as_ptr() as usize)
    }
}

/// Each of the three by itself, and none.
#[test]
fn what_a_ship_has_is_read_one_by_one() {
    let (none, missiles) = (Has::default(), [7, 8]);
    assert_eq!(has(Ship::new(&[], false, 0).at()), none);
    assert_eq!(has(Ship::new(&missiles, false, 0).at()), Has { is_chased: true, ..none });
    assert_eq!(has(Ship::new(&[], true, 0).at()), Has { is_enough: true, ..none });
    assert_eq!(has(Ship::new(&[], false, 0x1000).at()), Has { throws: true, ..none });
}

/// THE FAULT: two missiles its owner alone knew of flew at the ship and were enough, and it was in the midst of throwing. Behind
/// the crossing it is as on a PC that knew of none. The byte's neighbours, the numbers of the missiles and each throw's time stay.
#[test]
fn a_ship_that_crosses_has_none_of_it() {
    let (missiles, time) = ([7, 8], 99.5_f64.to_bits());
    let throws = [[0x1000, 3, time], [0x2000, u64::MAX, time]];
    let first = throws.as_ptr() as usize;
    let list = [first, first + size_of_val(&throws), first + size_of_val(&throws)];
    let mut ship = Ship::new(&missiles, true, list.as_ptr() as usize);
    ship.0[ENOUGH / 8] = u64::MAX;
    over(ship.at());
    let has = has(ship.at());
    assert_eq!((has.is_chased, has.is_enough), (false, false));
    assert_eq!(ship.0[ENOUGH / 8], !(0xff << (8 * (ENOUGH % 8))));
    assert_eq!((ship.0[MISSILES[0] / 8], missiles), (missiles.as_ptr() as u64, [7, 8]));
    // X4 itself takes the list away: it is its own memory.
    assert!(has.throws && ship.0[THROWS / 8] == list.as_ptr() as u64);
    let words = |of: usize| (0..2).map(move |i| Address::new(first + i * THROW).offset(of));
    assert!(words(0).all(|at| at.load_plain::<u64>() == 0));
    assert!(words(MANY).all(|at| at.load_plain::<u32>() == 0));
    assert!(words(16).all(|at| at.load_plain::<u64>() == time));
}

/// Nothing is touched beyond what there is: a ship without any of it, and one with an empty list.
#[test]
fn a_ship_with_nothing_stays_as_it_is() {
    let list = [0_usize; 3];
    for throws in [0, list.as_ptr() as usize] {
        let ship = Ship::new(&[], false, throws);
        let before = ship.0;
        over(ship.at());
        assert_eq!((ship.0, list), (before, [0; 3]));
    }
}

extern "C" fn is_a_ship(_: Address, class: i32) -> i32 {
    (class == CONTAINER as i32).into()
}

extern "C" fn is_a_player(_: Address, _: i32) -> i32 {
    0
}

/// ROW 636: a player who is aboard crosses as well. Where a ship has its missiles, X4's list of the ships near them stands: how far
/// the first is and the way back from the second. Where a ship has its throws, the third one's number, which is no address. All of it
/// stays as it is, and nobody looks at that number. A ship still has none of it behind the crossing.
#[test]
fn a_player_who_crosses_keeps_what_is_theirs() {
    let crosses = |is_class: extern "C" fn(Address, i32) -> i32, throws: usize| {
        let mut table = [0_usize; component::slot::IS_CLASS.0 as usize + 1];
        table[component::slot::IS_CLASS.0 as usize] = is_class as usize;
        let mut own = Ship::new(&[], true, throws);
        own.0[0] = table.as_ptr() as usize as u64;
        own.0[MISSILES[0] / 8] = 0x000f_0000_4cd5_3063;
        own.0[MISSILES[1] / 8] = 0x1_1519_05f0;
        let before = own.0;
        crossed(own.at(), 7);
        (own.0 == before, own.at().offset(MISSILES[1]).load_plain::<u64>())
    };
    assert_eq!(crosses(is_a_player, 0x13_1552), (true, 0x1_1519_05f0));
    assert_eq!(crosses(is_a_ship, 0), (false, 0x000f_0000_4cd5_3063));
}
