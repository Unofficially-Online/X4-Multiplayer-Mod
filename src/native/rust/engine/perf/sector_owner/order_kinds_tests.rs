//! Tests of the numbers a script keeps of a far ship's order, and of the list of kinds.
extern crate std;
use std::collections::BTreeSet;

use super::order_kinds::{LAST, NAMES, NONE, kind, name_of, standing_for, stands_for};

/// The place in X4's table: the lowest bits of an order's number.
const PLACE: u64 = 0x3_ffff;

/// It says which ship and which of its two orders, and X4 finds no order by it.
#[test]
fn a_number_stands_for_the_order_of_a_ship() {
    for key in [1, 0x73cc9, 0xffff_ffff, (1 << 40) - 1, MADE, MADE | 5, u64::MAX] {
        for by_default in [false, true] {
            let name = name_of(key).expect("there is room");
            let number = standing_for(name, by_default);
            assert_eq!(stands_for(number), Some((name, by_default)));
            assert_eq!(number & PLACE, 0);
        }
    }
}

/// The key of a ship that was made in step 5,000 (MEASURED: such keys begin with 8 and have the step above 40 bits).
const MADE: u64 = 1 << 63 | 5_000 << 40;

/// Ships that were made since the start have names as every other, each its own, whatever step they were made in.
#[test]
fn a_ship_made_since_the_start_has_a_name() {
    let names = [7, 8, MADE | 7, MADE | 8, MADE | 0xff_ffff_fff7].map(name_of);
    assert!(names.iter().all(Option::is_some));
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
    assert_eq!(name_of(MADE | 7), name_of((MADE + (1 << 40)) | 7), "the step has no room");
}

/// A ship without a key, or with one that has no room, has no such number.
#[test]
fn a_key_without_room_stands_for_nothing() {
    assert_eq!([0, 1 << 40, 1 << 41, u64::MAX >> 1].map(name_of), [None; 4]);
}

/// X4's own numbers have a place, and nothing above 34 bits.
#[test]
fn an_orders_own_number_stands_for_nothing_else() {
    for number in [0, 1, 0x3_8001, 0x3_ffff_ffff, 0x3_fffc_0000, 0xa << 60, 0xa << 60 | 1 << 18 | 7, u64::MAX]
    {
        assert_eq!(stands_for(number), None, "{number:x}");
    }
}

/// No kind stands there twice, and there is none before X4's are looked for.
#[test]
fn each_kind_has_one_number() {
    assert_eq!(NAMES.iter().collect::<BTreeSet<_>>().len(), usize::from(LAST));
    assert_eq!([NONE, 1, LAST, LAST + 1].map(kind), [0; 4]);
}
