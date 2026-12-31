//! What the record says, and what X4 is given to read. X4's own part runs in the game only.
use x4::Address;
use x4::data::construction_sequence::proposed as sequence;
use x4::data::value::proposed::TYPE_CONSTRUCTION_SEQUENCE;

use super::expands::{Held, is_told, modules_in, told};
use super::lacks;
use super::yards::NO_KEY;

#[test]
fn a_record_names_the_station_its_storage_and_the_step() {
    let numbers = told(7, 8, 12, 4_000);
    assert_eq!(numbers[..2], [7, 8]);
    assert_eq!(numbers[lacks::STEP], 4_000);
    assert!(!lacks::is_lacking(&numbers));
    // What is no key can not be taken for one, and tells that a task for this station is on its way.
    assert_eq!(numbers[2..4], [7 | NO_KEY, 12 | NO_KEY]);
}

#[test]
fn a_plan_that_changed_on_the_way_is_not_the_one_told() {
    let numbers = told(7, 8, 12, 4_000);
    let plan = |modules: u64| [0x100, 0x100 + modules * 8, 0, 0, 0, 0, 0];
    assert!(is_told(plan(12), &numbers));
    assert!(!is_told(plan(13), &numbers));
    assert!(!is_told(plan(0), &numbers));
}

#[test]
fn x4_finds_the_plan_where_it_reads_it_and_does_not_let_it_go() {
    let plan = core::array::from_fn(|i| 0x100 + i as u64);
    let held = Held::new(plan);
    assert_eq!(held.at().load_plain::<u32>(), 1, "its one holder");
    assert_eq!(held.at().offset(sequence::IN_VALUE as usize).load_plain::<[u64; 7]>(), plan);
    assert!(held.at().value().is_multiple_of(16));
}

#[test]
fn a_plan_in_an_event_says_how_many_modules_it_has() {
    let held = Held::new([0x100, 0x100 + 3 * 8, 0, 0, 0, 0, 0]);
    let of = |kind: u32, held: usize| {
        let value = [u64::from(kind), held as u64];
        modules_in(Address::new(value.as_ptr().expose_provenance()))
    };
    let at = held.at().value();
    assert_eq!(of(TYPE_CONSTRUCTION_SEQUENCE, at), 3);
    assert_eq!(of(TYPE_CONSTRUCTION_SEQUENCE, 0), 0);
    assert_eq!(of(0, at), 0, "X4 says nothing when it could not lay one out");
}
