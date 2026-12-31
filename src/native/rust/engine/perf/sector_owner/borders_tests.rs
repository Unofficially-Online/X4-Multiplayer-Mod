//! Tests of a player's ship at a border.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Address;
use x4::data::class_id::proposed::{COMPUTER, NPC, SHIP};
use x4::data::{component, ship};

use super::borders::{Wait, has_player, is_player, next};

/// How often the made up class was asked who flies its object.
static ASKED: AtomicU64 = AtomicU64::new(0);

extern "C" fn is_a_ship(_: Address, class: i32) -> i32 {
    (class == SHIP as i32).into()
}

extern "C" fn is_nothing(_: Address, _: i32) -> i32 {
    0
}

/// The object itself sits there, which is of no class when it is no ship.
extern "C" fn flies(own: Address, pilot: Address) -> Address {
    ASKED.fetch_add(1, Relaxed);
    pilot.store_plain::<Address>(own);
    pilot
}

/// Only a ship is asked who flies it: behind the table of a player's own person there is no such function, and X4 ended there.
#[test]
fn nobody_asks_a_person_who_flies_them() {
    let asked_of = |is_class: extern "C" fn(Address, i32) -> i32| {
        let mut table = [0_usize; ship::slot::PILOT_VSLOT.0 as usize + 1];
        table[component::slot::IS_CLASS.0 as usize] = is_class as usize;
        table[ship::slot::PILOT_VSLOT.0 as usize] =
            flies as extern "C" fn(Address, Address) -> Address as usize;
        let object = [table.as_ptr() as usize];
        let before = ASKED.load(Relaxed);
        let has = has_player(Address::new(object.as_ptr() as usize));
        (has, ASKED.load(Relaxed) - before)
    };
    assert_eq!(asked_of(is_a_ship), (true, 1));
    assert_eq!(asked_of(is_nothing), (false, 0));
}

/// It says once that it waits, goes when the sector is nobody's, and says it again after half a minute.
#[test]
fn a_ship_waits_for_another_pcs_sector() {
    let (waits, tells, goes) = next(Wait::NONE, [7, 9], true, 100);
    assert_eq!((waits, tells, goes), (Wait { ship: 7, sector: 9, since: 100, slots: 0 }, true, false));
    assert_eq!(next(waits, [7, 9], true, 101), (waits, false, false));
    assert_eq!(next(waits, [7, 9], false, 140), (Wait::NONE, false, true));
    assert_eq!(next(waits, [7, 9], true, 701), (Wait { since: 701, ..waits }, true, false));
}

/// At the controls sits a player when X4 says it is neither a person nor a computer: a Xenon ship's pilot is none.
#[test]
fn a_computer_that_flies_is_no_player() {
    assert!(is_player(|_| Some(false)));
    assert!(!is_player(|class| Some(class == NPC)));
    assert!(!is_player(|class| Some(class == COMPUTER)));
    assert!(!is_player(|_| None));
}

/// A ship that turns to another sector meanwhile says so, and one that need not wait says nothing.
#[test]
fn a_ship_that_goes_elsewhere_says_it_anew() {
    let waits = Wait { ship: 7, sector: 9, since: 100, slots: 0 };
    assert_eq!(
        next(waits, [7, 8], true, 150),
        (Wait { ship: 7, sector: 8, since: 150, slots: 0 }, true, false)
    );
    assert_eq!(next(Wait::NONE, [7, 9], false, 5), (Wait::NONE, false, true));
}
