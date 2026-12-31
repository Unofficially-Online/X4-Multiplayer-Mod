//! The lists X4 looks for rocks in are the same on every PC behind an opening.
extern crate std;
use std::vec::Vec;

use x4::Address;

use super::in_fields::{Home, Thing, each_once, home_of, join_field, leave_field, leave_region, more};

/// Made up memory of X4's.
fn words(own: &[u64]) -> Address {
    Address::new(own.to_vec().leak().as_ptr().expose_provenance())
}

/// A field with these in its list, in this order, and a place for each.
fn field(things: &[Address]) -> Address {
    let mut own = [0_u64; 0x14];
    let end = words(&[0; 3]);
    end.store_plain([end, end]);
    own[0x90 / 8] = end.value() as u64;
    let field = words(&own);
    things.iter().for_each(|thing| join_field(field, words(&[0, 0, thing.value() as u64])));
    field
}

/// What stands in the list of `field`, from the first to the last; backwards it is the same, and X4's count is right.
fn listed(field: Address) -> Vec<Address> {
    let end = field.offset(0x90).load_plain::<Address>();
    let walk = |way: usize| {
        let mut all = Vec::new();
        let mut at = end.offset(way).load_plain::<Address>();
        while at != end {
            all.push(at.offset(0x10).load_plain::<Address>());
            at = at.offset(way).load_plain::<Address>();
        }
        all
    };
    let (all, mut back) = (walk(0), walk(8));
    back.reverse();
    assert_eq!(all, back);
    assert_eq!(field.offset(0x98).load_plain::<u64>(), all.len() as u64);
    all
}

/// The rock with the name `key`, out of `field`.
fn rock(key: u64, own: Address, field: Address) -> Thing {
    let region = Address::new(0x1000);
    Thing { key, own, region, field, home: Home::Field, place: Address::NULL, was_regions: false }
}

/// Three rocks and one of another sector, and what a PC has of them in its field's list: the list behind an opening, and how many
/// were in none.
fn opens(rocks: &[Address; 3], other: Address, had: &[Address]) -> (Vec<Address>, usize) {
    let field = field(had);
    let mut all: Vec<Thing> =
        [(7, rocks[0]), (3, rocks[1]), (5, rocks[2])].map(|(key, own)| rock(key, own, field)).to_vec();
    all.sort_unstable_by_key(|own| own.own.value());
    leave_field(field, &mut all, |_, _| panic!("each one has one place"));
    assert!(listed(field).iter().all(|&own| own == other));
    all.sort_unstable_by_key(|own| own.key);
    let lost = all.iter().filter(|own| own.place.is_null()).count();
    for own in &all {
        let new = || words(&[0, 0, own.own.value() as u64]);
        join_field(field, if own.place.is_null() { new() } else { own.place });
    }
    (listed(field), lost)
}

/// THE FAULT (row 109): two rocks somebody held were in no list on the PC whose player had been away, and in another order on the
/// other one.
#[test]
fn the_lists_are_the_same_behind_an_opening() {
    let [first, second, third, other] = [1, 2, 3, 4].map(|own| words(&[own]));
    let rocks = [first, second, third];
    let away = opens(&rocks, other, &[other, first]);
    let there = opens(&rocks, other, &[first, other, third, second]);
    assert_eq!(away.0, [other, second, third, first], "by their names, behind what lies elsewhere");
    assert_eq!(there.0, away.0);
    assert_eq!([away.1, there.1], [2, 0]);
    assert_eq!(opens(&rocks, other, &[]), ([second, third, first].to_vec(), 3));
}

/// A thing that has two places leaves both, and keeps one.
#[test]
fn a_place_too_many_goes_back() {
    let own = words(&[1]);
    let field = field(&[own, own]);
    let mut all = [rock(1, own, field)];
    let mut spare = Vec::new();
    leave_field(field, &mut all, |at, thing| spare.push((at, thing)));
    assert!(listed(field).is_empty());
    assert_eq!(spare.len(), 1);
    assert_eq!(spare[0].1, own);
    assert!(!all[0].place.is_null() && all[0].place != spare[0].0);
}

/// A field X4 has made no list for yet is left alone.
#[test]
fn no_list_is_no_harm() {
    let field = words(&[0; 0x14]);
    leave_field(field, &mut [rock(1, words(&[1]), field)], |_, _| panic!("nothing stands there"));
}

/// Pieces leave the region's list, and what is of another sector, or no more, stays in its order.
#[test]
fn a_piece_leaves_its_regions_list() {
    let [piece, other] = [words(&[1]), words(&[2])];
    let numbers = words(&[11, 12, 13, 12, 14]);
    let list = words(&[numbers.value() as u64, numbers.value() as u64 + 40, numbers.value() as u64 + 40]);
    let mut all = [rock(1, piece, Address::NULL)];
    leave_region(list, &mut all, |runtime| match runtime {
        12 => Some(piece),
        13 => None,
        _ => Some(other),
    });
    let [begin, end, room] = list.load_plain::<[usize; 3]>();
    assert_eq!([end - begin, room - begin], [24, 40]);
    assert_eq!(numbers.load_plain::<[u64; 3]>(), [11, 13, 14]);
    assert!(all[0].was_regions);
}

#[test]
fn each_goes_where_x4_would_have_it() {
    let [kind, other] = [Address::new(0x10), Address::new(0x20)];
    assert_eq!(home_of(kind, Some(kind)), Home::Field);
    assert_eq!(home_of(kind, Some(other)), Home::Region, "a piece of a broken rock");
    assert_eq!(home_of(kind, None), Home::Loose, "it came with a save");
}

#[test]
fn a_field_is_gone_through_once() {
    let [first, second] = [Address::new(0x10), Address::new(0x20)];
    let all = [first, second, first, Address::NULL].map(|field| rock(1, Address::NULL, field));
    assert_eq!(each_once::<2>(&all, |own| own.field), Some(([first, second], 2)));
    assert_eq!(each_once::<1>(&all, |own| own.field), None, "there is no room");
}

/// One number says which they were, where they belong, and in which order.
#[test]
fn the_sum_tells_them_apart() {
    let one = rock(1, Address::NULL, Address::NULL);
    let two = Thing { key: 2, ..one };
    let of = |all: &[Thing]| all.iter().fold(0, more);
    assert_ne!(of(&[one, two]), of(&[two, one]));
    assert_ne!(of(&[one]), of(&[Thing { home: Home::Region, ..one }]));
}
