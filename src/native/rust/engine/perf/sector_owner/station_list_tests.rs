extern crate std;

use std::vec::Vec;

use x4::Row;

use super::station_list::{Stands, changes, numbers, write};

/// The station with this key in a zone.
const fn one(key: u64, zone: u64) -> Stands {
    Stands { key, sector: 0x2_988c, zone, place: 7, owner: 9, state: 0, parts: [3, 4] }
}

#[test]
fn a_list_says_what_is_otherwise_than_a_round_ago() {
    let old = [one(1, 5), one(2, 5), one(4, 5)];
    let new = [one(1, 5), one(2, 6), one(3, 5)];
    let otherwise: Vec<_> = changes(old.into_iter(), new.into_iter()).collect();
    assert_eq!(otherwise, [(2, Some(one(2, 6))), (3, Some(one(3, 5))), (4, None)]);
    assert_eq!(changes(new.into_iter(), new.into_iter()).next(), None);
    // From nothing all are new.
    assert_eq!(changes([].into_iter(), new.into_iter()).count(), 3);
}

#[test]
fn a_station_in_another_zone_is_in_another_number() {
    let (all, groups) = numbers([one(1, 5), one(34, 5)].into_iter());
    let (other, others) = numbers([one(1, 5), one(34, 6)].into_iter());
    assert_ne!(all, other);
    assert_eq!((groups[1], groups[2] == others[2]), (others[1], false));
}

#[test]
fn a_line_names_sector_zone_place_owner_state_and_parts() {
    let mut out = [0; 200];
    let mut row = Row::begin(&mut out);
    write(&mut row, 0x72ad7, Some(one(0x72ad7, 0x2_9cf4)));
    write(&mut row, 0x1f, None);
    let length = row.len();
    assert_eq!(&out[..length], b" *72ad7:2988c/29cf4/7/9/0/3.4 *1f:gone");
}
