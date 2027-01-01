//! The lists X4 looks for rocks in are the same on every PC behind an opening.
extern crate std;
use std::vec::Vec;

use x4::Address;

use super::in_fields::{
    Home, Thing, each_once, home_again, home_of, join_field, leave_field, leave_region, more, puts_again,
};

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

/// A region whose list holds the things with these runtime IDs, and has room for more.
fn region(things: &[u64]) -> Address {
    let mut own = [0_u64; 0x2b8 / 8];
    let mut room = things.to_vec();
    room.resize(8, 0);
    let first = words(&room);
    let at = |many: usize| first.offset(8 * many).value() as u64;
    (own[0x2a0 / 8], own[0x2a8 / 8], own[0x2b0 / 8]) = (at(0), at(things.len()), at(8));
    words(&own)
}

/// The runtime IDs in the list of `region`.
fn listed_in(region: Address) -> Vec<u64> {
    let [begin, end] = region.offset(0x2a0).load_plain::<[usize; 2]>();
    (begin..end).step_by(8).map(|at| Address::new(at).load_plain::<u64>()).collect()
}

/// Two pieces without a region, 21 with the name 7 and 22 with the name 3, on a PC on which the lists of two regions hold `had`:
/// the lists behind an opening, which pieces were in none, and in which order they came.
fn opens_again(had: [&[u64]; 2], home: Home) -> ([Vec<u64>; 2], Vec<bool>, Vec<u64>) {
    let regions = had.map(region);
    let pieces = [21, 22].map(|runtime| words(&[0, runtime]));
    let names = [(7, pieces[0]), (3, pieces[1])];
    let mut all = names.map(|(key, own)| Thing { region: regions[0], home, ..rock(key, own, Address::NULL) });
    let find = |runtime| pieces.iter().copied().find(|own| own.offset(8).load_plain::<u64>() == runtime);
    let (mut lost, mut order) = (Vec::new(), Vec::new());
    puts_again(&mut all, &regions, &[], find, |thing, was_in, is_in| {
        assert!(is_in);
        lost.push(!was_in);
        order.push(thing.key);
    });
    (regions.map(listed_in), lost, order)
}

/// THE FAULT (row 470): a piece of ice a miner had given up stood in its region's list on the PC that had had the sector, and in
/// none on the other one, whose scripts did not find it.
#[test]
fn a_piece_without_a_region_is_in_one_list_on_every_pc() {
    let there = opens_again([&[11, 12], &[22, 13, 21]], Home::Region);
    let away = opens_again([&[11, 12], &[13]], Home::Region);
    assert_eq!(there.0, [[11, 12, 22, 21].to_vec(), [13].to_vec()], "by their names, behind the others");
    assert_eq!(away.0, there.0);
    assert_eq!([there.1, away.1], [[false; 2].to_vec(), [true; 2].to_vec()]);
    assert_eq!([there.2, away.2], [[3, 7], [3, 7]]);
}

/// Where nobody sees the region X4 has none in its list, and would end what is put there.
#[test]
fn where_nobody_looks_it_is_in_no_list() {
    let there = opens_again([&[21, 11], &[22]], Home::Loose);
    assert_eq!(there.0, [[11].to_vec(), Vec::new()]);
    assert_eq!(opens_again([&[11], &[]], Home::Loose).0, there.0);
}

/// One that stands in the list of a field here goes to the end of the first field's that makes its kind.
#[test]
fn a_piece_leaves_the_lists_of_fields() {
    let [piece, other] = [words(&[0, 21]), words(&[0, 11])];
    let [first, second] = [field(&[other]), field(&[piece, other])];
    let mut all = [rock(7, piece, first)];
    puts_again(&mut all, &[], &[first, second], |_| None, |_, was_in, is_in| assert!(was_in && is_in));
    assert_eq!([listed(first), listed(second)], [[other, piece].to_vec(), [other].to_vec()]);
}

#[test]
fn a_piece_without_a_region_has_one_home() {
    let [kind, other, first, second] = [0x10, 0x20, 0x30, 0x40].map(Address::new);
    let fields = || [(first, other), (second, kind), (first, kind)].into_iter();
    assert_eq!(home_again(kind, fields(), true), (Home::Field, second), "the first that makes its kind");
    assert_eq!(home_again(kind, fields(), false), (Home::Field, second));
    let nothing = Address::NULL;
    assert_eq!(home_again(first, fields(), true), (Home::Region, nothing), "no field makes splinters");
    assert_eq!(home_again(first, fields(), false), (Home::Loose, nothing), "nobody sees it");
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
