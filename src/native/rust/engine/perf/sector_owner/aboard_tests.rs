//! Who is told aboard what dies.
extern crate std;
use std::{boxed::Box, vec::Vec};

use x4::Cell;

use super::aboard::{Heard, MOST, TOGETHER, dies_in, go_down, is_dying_in, list, listed, parts, untold};
use super::lasts::Lasts;
use super::lots;
use super::passing;
use super::records::{ABOARD, DOORS, Numbers};

/// `count` ships and their docks.
fn ships(count: usize) -> Vec<Cell<[u64; 2]>> {
    (0..count as u64).map(|i| Cell::new([0x100 + i, 0x900 + i])).collect()
}

/// What `heard` has for `of`.
fn taken(heard: &Heard, of: u64, count: usize) -> Option<Vec<[u64; 2]>> {
    heard.take(of, count).map(|own| own.iter().map(Cell::get).collect())
}

/// A list comes back as it was told, however long, and is good for one death.
#[test]
fn a_list_is_read_as_it_was_told() {
    let heard = Box::new(Heard::new());
    for count in [1, TOGETHER, TOGETHER + 1, MOST] {
        let told = ships(count);
        let records: Vec<Numbers> = parts(0x55, &told).collect();
        assert_eq!(records.len(), count.div_ceil(TOGETHER));
        records.iter().for_each(|numbers| heard.hear(numbers));
        assert_eq!(taken(&heard, 0x55, count), Some(told.iter().map(Cell::get).collect()));
        assert_eq!(taken(&heard, 0x55, count), None);
    }
}

/// THE FAULT (row 552): a tower told to go down with its ship began to leave between the record's step and X4's kill, one step
/// behind it, and lived on at its owner. In that step X4 kills with it just those that were told with this one.
#[test]
fn who_goes_down_is_known_still_when_x4_kills() {
    let all = Lasts::<4, 4>::new();
    for one in [[2_594, 0x1, 0x10, 0x11], [2_595, 0xe1444, 0xa47, 0xe1454], [2_595, 0x2, 0x20, 0x21]] {
        all.add(one);
    }
    let now = |of, tick| go_down(&all, of, tick).collect::<Vec<_>>();
    assert_eq!(now(0xe1444, 2_596), [[0xa47, 0xe1454]]);
    assert_eq!(now(0xe1444, 2_595), [[0xa47, 0xe1454]]);
    assert!(now(0xe1444, 2_597).is_empty() && now(0x3, 2_596).is_empty());
}

/// THE FAULT (sr19-still, 4,639): a ship went from one sector to another of the same owner, and nobody was told who was aboard.
/// Who is goes with the crossing now: it comes back as it was told, also when it is nobody, which is not the same as no word.
#[test]
fn who_goes_along_is_read_as_it_was_told() {
    let mut piece = [0xeeu8; 8 + 16 * 3];
    let room = ships(3);
    for count in [0, 1, 3] {
        let told = ships(count);
        let bytes = list(&told, &mut piece).expect("room");
        assert_eq!(bytes, 8 + 16 * count);
        let read =
            |bytes: &[u8]| listed(bytes, &room).map(|own| own.iter().map(Cell::get).collect::<Vec<_>>());
        assert_eq!(read(&piece[..bytes]), Some(told.iter().map(Cell::get).collect()));
        assert_eq!(read(&piece[..bytes - 1]), None, "cut short");
    }
    assert!(listed(&[], &room).is_none(), "nobody could say: each PC takes along who is there");
    assert!(listed(&piece, &room[..2]).is_none(), "more than there is room for");
    assert_eq!(list(&ships(4), &mut piece), None);
}

/// THE FAULT (gate50-a4, 5,454): a ship laid out a laser tower and died in the same step, and its owner had told who is aboard before.
/// Whoever he told of stays as told; one without a name yet, and one named since, come off.
#[test]
fn what_was_laid_out_last_is_told_by_nobody() {
    let told = ships(2);
    let found = [(1, Some(0x100)), (2, None), (3, Some(0x101)), (4, Some(0x102))];
    let off = |ships: &[Cell<[u64; 2]>]| untold(ships, found.into_iter()).collect::<Vec<_>>();
    assert_eq!(off(&told), [2, 4]);
    assert_eq!(off(&[]), [1, 2, 3, 4], "he told that nobody is aboard");
}

/// Where somebody dies nothing moves in the record's step and the next, in which X4 does it; elsewhere all goes on.
#[test]
fn a_sector_waits_for_a_death() {
    const SECTORS: core::ops::Range<u64> = 0x7000_0001..0x7000_000b;
    for sector in SECTORS {
        dies_in(sector, 400, 3);
        dies_in(sector, 400, 3);
    }
    for sector in SECTORS {
        assert_eq!([399, 400, 401, 402].map(|tick| is_dying_in(sector, tick)), [false, true, true, false]);
    }
    dies_in(SECTORS.start, 402, 3);
    assert!(is_dying_in(SECTORS.start, 403));
    assert!(!is_dying_in(SECTORS.end, 400));
    dies_in(0, 400, 3);
    assert!(!is_dying_in(0, 400)); // a sector without a name is nobody's
}

/// A fighter with nobody aboard was shot: all others around it go on. Where one is aboard, or nobody could say who is (0),
/// the sector stands.
#[test]
fn a_sector_goes_on_when_nobody_is_aboard() {
    const SECTORS: [u64; 2] = [0x7000_0101, 0x7000_0102];
    let stands = |sector| [499, 500, 501, 502].map(|tick| is_dying_in(sector, tick));
    dies_in(SECTORS[0], 500, 1);
    assert_eq!(stands(SECTORS[0]), [false; 4]);
    for (sector, told) in SECTORS.into_iter().zip([2, 0]) {
        dies_in(sector, 500, told);
        dies_in(sector, 501, 1);
        assert_eq!(stands(sector), [false, true, true, false]);
    }
}

/// Half a list, another's, or one too long is none.
#[test]
fn a_list_that_is_not_whole_is_none() {
    let heard = Box::new(Heard::new());
    let told = ships(7);
    let records: Vec<Numbers> = parts(0x55, &told).collect();
    heard.hear(&records[0]);
    heard.hear(&records[2]);
    assert_eq!(taken(&heard, 0x55, 7), None);
    records.iter().for_each(|numbers| heard.hear(numbers));
    assert_eq!(taken(&heard, 0x56, 7), None);
    let long = ships(MOST + 1);
    parts(0x55, &long).for_each(|numbers| heard.hear(&numbers));
    assert_eq!(taken(&heard, 0x55, MOST), None);
}

/// A death with nobody aboard, which may go by a list that waits for its own death, leaves that list as it is.
#[test]
fn a_death_with_nobody_aboard_takes_no_list() {
    let heard = Box::new(Heard::new());
    let told = ships(2);
    assert_eq!(parts(0x55, &told[..0]).count(), 0);
    parts(0x55, &told).for_each(|numbers| heard.hear(&numbers));
    assert_eq!(taken(&heard, 0x77, 0), Some(Vec::new()));
    assert_eq!(taken(&heard, 0x55, 2).map(|own| own.len()), Some(2));
}

/// The list has a door, may go together with its death, and never leaves its place before it.
#[test]
fn a_list_stays_before_its_death() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&ABOARD)).count(), 1);
    assert_eq!(lots::weight(ABOARD), Some(1));
    assert_eq!(passing::names_at(ABOARD), None);
}
