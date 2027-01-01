//! Tests of whose signs and mist are made anew. What X4 makes and takes away no test without a game shows.
extern crate std;

use x4::Address;
use x4::data::component::CREATION_MODE;
use x4::data::component::slot::{IS_CLASS, IS_REAL_CLASS};

use super::signs::{Does, does, is_station, was_made_as_one};

/// A station that lives is done as before, whatever X4's mark says; one being built, too; a wreck gets nothing; and what has another
/// mark is let be.
#[test]
fn whose_things_are_made_anew() {
    assert_eq!([0, 1, 2, 3].map(|mode| does(true, mode)), [Does::Renews; 4]);
    let hidden = [0, 1, 2, 3].map(|mode| does(false, mode));
    assert_eq!(hidden, [Does::Leaves, Does::Takes, Does::Renews, Does::Leaves]);
}

/// THE FAULT, rslong-0595w19-1: of a station that is being built X4 says that it is none, by slot 573 as its own code has it, and so
/// none was looked at. Slot 572 says what it was made as.
#[test]
fn a_station_being_built_is_found() {
    const STATION: i32 = 0x62;
    /// 32 bits wide, as `is_class` reads X4's answer: of a byte the rest would be chance.
    extern "C" fn stands(own: Address, class: i32) -> i32 {
        (class == STATION && own.offset(CREATION_MODE).load_plain::<u32>() == 0).into()
    }
    extern "C" fn made(_: Address, class: i32) -> u8 {
        (class == STATION).into()
    }
    let mut table = [0u64; 574];
    table[IS_CLASS.offset() / 8] = stands as usize as u64;
    table[IS_REAL_CLASS.offset() / 8] = made as usize as u64;
    for (mode, is_one, what) in [(0, true, Does::Leaves), (1, false, Does::Takes), (2, false, Does::Renews)] {
        let mut object = [0u64; 16];
        object[0] = table.as_ptr() as u64;
        object[CREATION_MODE / 8] = mode;
        let own = Address::new(object.as_ptr() as usize).component().expect("an object");
        assert_eq!((is_station(own), was_made_as_one(own)), (is_one, true), "state {mode}");
        assert_eq!(does(false, mode as u32), what);
    }
}
