//! Tests of the looks at empty zones: when one goes, X4's own count and list, and what the row says.
extern crate std;
use std::string::String;

use x4::{Address, Row};

use super::empties::{Empties, Fate, entry, fields, forget, is_held, node, note};

/// Empty at two looks in a row, and nobody told in between: on every PC, whatever X4 counts there.
#[test]
fn a_zone_goes_when_nobody_told_since_the_last_look() {
    let all = Empties::<4>::new();
    assert_eq!(all.look(1000, 0xa1, true), Fate::Stays);
    assert_eq!(all.look(2200, 0xa1, true), Fate::Goes);
    // It is forgotten then.
    assert_eq!(all.look(3400, 0xa1, true), Fate::Stays);
    all.holds(0xa1);
    assert_eq!(all.look(4600, 0xa1, true), Fate::Stays);
    assert_eq!(all.look(5800, 0xa1, true), Fate::Goes);
}

/// What was in it in between counts, and so does a look that is long ago.
#[test]
fn a_zone_that_was_not_empty_begins_anew() {
    let all = Empties::<4>::new();
    assert_eq!(all.look(1000, 0xa1, true), Fate::Stays);
    assert_eq!(all.look(2200, 0xa1, false), Fate::Lived);
    assert_eq!(all.look(3400, 0xa1, true), Fate::Stays);
    assert_eq!(all.look(9401, 0xa1, true), Fate::Stays);
    all.clear();
    assert_eq!(all.look(10_000, 0xa1, true), Fate::Stays);
}

/// Without room a zone stays, and there is room again when one goes, or was not looked at for long.
#[test]
fn a_zone_without_room_stays() {
    let all = Empties::<2>::new();
    assert_eq!([0xa1, 0xa2, 0xa3].map(|key| all.look(1000, key, true)), [Fate::Stays; 3]);
    all.holds(0xa3);
    assert_eq!(all.look(2200, 0xa3, true), Fate::Stays);
    assert_eq!(all.look(2201, 0xa1, true), Fate::Goes);
    assert_eq!([3400, 4600].map(|tick| all.look(tick, 0xa3, true)), [Fate::Stays, Fate::Goes]);
    assert_eq!([0xa4, 0xa5].map(|key| all.look(7001, key, true)), [Fate::Stays; 2]);
    assert_eq!([0xa4, 0xa5].map(|key| all.look(8201, key, true)), [Fate::Goes; 2]);
}

/// Somebody holds it, somebody did within the last second, nobody does.
#[test]
fn x4_counts_who_holds_a_zone() {
    assert!(is_held(Some((2, 1.0)), 100.0));
    assert!(is_held(Some((0, 99.5)), 100.0));
    assert!([Some((0, 99.0)), Some((-1, 1.0)), None].into_iter().all(|entry| !is_held(entry, 100.0)));
}

/// A node as X4's: its own ID, how many hold the zone, since when; the smaller and the greater one below it.
fn node_of(runtime: u64, holds: u32, since: f64, below: [usize; 2]) -> [u64; 7] {
    [0, below[0] as u64, below[1] as u64, 0, runtime, u64::from(holds), since.to_bits()]
}

#[test]
fn a_zone_is_found_by_its_number() {
    let at = |own: &[u64; 7]| core::ptr::from_ref(own).expose_provenance();
    let (low, high) = (node_of(5, 1, 2.5, [0, 0]), node_of(9, 3, 7.5, [0, 0]));
    let first = node_of(7, 0, 4.5, [at(&low), at(&high)]);
    let find = |runtime| node(Address::new(at(&first)), runtime).map(entry);
    assert_eq!([5, 7, 9].map(find), [Some((1, 2.5)), Some((0, 4.5)), Some((3, 7.5))]);
    assert_eq!([4, 6, 8, 10].map(find), [None; 4]);
    assert_eq!(node(Address::NULL, 7).map(entry), None);
}

/// The row as it stands now.
fn show() -> String {
    let mut out = [0; 1024];
    let mut row = Row::begin(&mut out);
    fields(&mut row);
    let length = row.len();
    String::from_utf8(out[..length].to_vec()).unwrap()
}

/// The sum: two looks of one step in another order are the same, another end of one is not; the last empty ones have names.
#[test]
fn the_same_looks_give_the_same_sum_in_any_order() {
    let after = |looks: &[(u64, u64, Fate, i32)]| {
        forget();
        looks.iter().for_each(|&(tick, key, fate, holds)| note(tick, key, fate, holds));
        show()
    };
    let sum = |row: &str| String::from(row.split("sown_ez_sum=").nth(1).unwrap().split(' ').next().unwrap());
    let own =
        after(&[(1138, 0xa1, Fate::Stays, 2), (1138, 0xa2, Fate::Goes, 0), (1140, 0xa3, Fate::Lived, 0)]);
    let turned =
        after(&[(1138, 0xa2, Fate::Goes, 0), (1140, 0xa3, Fate::Lived, 5), (1138, 0xa1, Fate::Stays, 1)]);
    let other =
        after(&[(1138, 0xa1, Fate::Goes, 0), (1138, 0xa2, Fate::Goes, 0), (1140, 0xa3, Fate::Lived, 0)]);
    assert_eq!(sum(&own), sum(&turned));
    assert_ne!(sum(&own), sum(&other));
    assert!(
        own.contains("sown_ez_lived=1 ")
            && own.contains("sown_ez_stays=1 ")
            && own.contains("sown_ez_goes=1 ")
    );
    assert!(own.contains("sown_ez_last=1138:a1:1:2+1138:a2:2:0"));
    forget();
}
