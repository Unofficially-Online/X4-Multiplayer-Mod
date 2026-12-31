//! Who is heard of where parts that turn stand, and what is kept of it.
extern crate std;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use super::records::{DOORS, TURNED};
use super::turned::{Known, One, Place, Table, Thing, is_due, is_heard, is_old, read, word};

/// The thing `key`, told by the PC of `by` in the step `tick`.
fn told(key: u64, by: u32, tick: u64) -> Thing {
    Thing::told(key, by, tick, true)
}

/// One part does it.
#[test]
fn its_record_has_one_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&TURNED)).count(), 1);
}

/// Things and their parts are read as they were written; what is cut is none, and a thing without a part takes no room.
#[test]
fn what_is_told_is_read_as_it_was_written() {
    let mut room = vec![0xee; 200];
    let mut used = 0;
    for (key, parts) in [(7u64, 2), (8, 0), (9, 1)] {
        let mut one = One::begins(&mut room[used..], key).expect("room");
        (0..parts).for_each(|at| one.part(key << 8 | at, 77.5 + at as f64));
        used += one.ends().expect("room");
    }
    let all = |bytes: &[u8]| {
        let mut all: Vec<(u64, Vec<(u64, u64)>)> = vec![];
        let is_whole = read(bytes, |key, parts| all.push((key, parts.collect())));
        (is_whole, all)
    };
    let (is_whole, told) = all(&room[..used]);
    let start = |at: f64| (77.5 + at).to_bits();
    assert!(is_whole);
    assert_eq!(told, [(7, vec![(0x700, start(0.0)), (0x701, start(1.0))]), (9, vec![(0x900, start(0.0))])]);
    assert!([1, 11, 13, used - 1].into_iter().all(|short| !all(&room[..short]).0));
    assert!(One::begins(&mut room[..11], 7).is_none());
    let mut small = One::begins(&mut room[..27], 7).expect("room for its head");
    small.part(1, 2.0);
    assert_eq!(small.ends(), None);
}

/// What is told of a thing stands in place of what was told before, and the others keep their parts when one goes.
#[test]
fn each_thing_has_the_last_word_told_of_it() {
    let table: Box<Table<3, 6>> = Box::new(Table::new());
    let parts = |from: u64, many: u64| (0..many).map(move |at| (at, ((from + at) as f64).to_bits()));
    let start = |key: u64, name: u64| table.of(key).and_then(|own| table.start(&own, name));
    assert!(table.put(told(7, 1, 100), parts(10, 2)) && table.put(told(8, 2, 101), parts(20, 3)));
    assert_eq!([start(7, 1), start(8, 2), start(7, 2), start(9, 0)], [Some(11.0), Some(22.0), None, None]);
    assert!(table.put(told(7, 2, 102), parts(30, 1)));
    assert_eq!(
        [start(7, 0), start(7, 1), start(8, 0), start(8, 2)],
        [Some(30.0), None, Some(20.0), Some(22.0)]
    );
    assert_eq!(table.of(7).map(|own| (own.by, own.tick)), Some((2, 102)));
    assert!(!table.put(told(9, 1, 103), parts(40, 3)), "no room for its parts");
    assert_eq!(table.of(9), None);
    table.keep(|own| own.key != 8);
    assert_eq!([start(7, 0), start(8, 0)], [Some(30.0), None]);
    assert!(table.put(told(9, 1, 103), parts(40, 3)) && table.put(told(10, 1, 103), parts(50, 1)));
    assert!(!table.put(told(11, 1, 103), parts(60, 1)), "no room for a thing");
    assert_eq!([start(9, 2), start(10, 0)], [Some(42.0), Some(50.0)]);
}

/// Of what a player is in that player's PC is heard and no other, the owner neither; of all else the owner, and the others while
/// it has said nothing.
#[test]
fn who_looks_at_it_is_heard() {
    for is_spoken in [false, true] {
        assert_eq!([1, 2, 3].map(|slot| is_heard(slot, Some(2), 1, is_spoken)), [false, true, false]);
        assert_eq!([1, 2].map(|slot| is_heard(slot, None, 1, is_spoken)), [true, !is_spoken]);
    }
}

/// The PC of the player in a thing moves nothing on it, and the one that told of another thing nothing while it can tell more; the
/// others stand as it says. What nobody told goes into the row, once it can be known that nobody did.
#[test]
fn nothing_moves_on_the_pc_that_looks() {
    let table: Box<Table<1, 1>> = Box::new(Table::new());
    assert!(table.put(told(7, 2, 100), [(1, 77.0f64.to_bits())].into_iter()));
    let own = table.of(7).expect("told");
    let place = |is_led, told, to_row, name| {
        let known = Known { is_led, told, to_row };
        (known.place(|own| table.start(own, name)), known.goes_on())
    };
    for to_row in [false, true] {
        assert_eq!(place(true, None, to_row, 1), (Place::Stays, false));
        assert_eq!(place(true, Some((own, true)), to_row, 1), (Place::Stays, false));
        assert_eq!(place(false, Some((own, false)), to_row, 1), (Place::From(77.0), true));
    }
    assert_eq!(place(false, Some((own, true)), false, 1), (Place::Stays, false));
    assert_eq!(place(false, Some((own, true)), true, 1), (Place::From(77.0), true), "it stands so already");
    for told in [None, Some((own, true)), Some((own, false))] {
        assert_eq!(place(false, told, true, 2).0, Place::Row);
        assert_eq!(place(false, told, false, 2).0, Place::Stays);
    }
}

/// The owner's PC looks first and the others some steps later, each again and again, and not for ever.
#[test]
fn the_owner_tells_first() {
    let of = |is_owner: bool| (0..5_000).filter(move |&since| is_due(since, is_owner)).collect::<Vec<u64>>();
    let [owners, others] = [true, false].map(of);
    assert_eq!((owners[0], owners[1], owners.len()), (1, 26, 40));
    assert_eq!((others[0], others[1], others.len()), (11, 36, 40));
}

/// What was told is kept while its sector waits to open and for a while behind that, and no longer: ships that cross would fill
/// the table in a long game.
#[test]
fn what_was_told_is_kept_until_it_is_so_everywhere() {
    for tick in [101, 5_000, 1_000_000] {
        assert!(!is_old(true, [0, 1], tick), "its sector waits");
    }
    assert_eq!([150, 200, 201].map(|tick| is_old(false, [0, 100], tick)), [false, false, true]);
    assert_eq!([201, 1_100, 1_101].map(|tick| is_old(false, [1_000, 100], tick)), [false, false, true]);
}

/// Switched off nobody is asked: what repeats itself goes into the row, whoever looks at it.
#[test]
fn switched_off_all_goes_into_the_row() {
    assert!(!super::loops::is_whole());
    assert_eq!(Known::NOTHING.place(|_| Some(77.0)), Place::Row);
}

/// Who looks is asked in every session, but where a test has switched it off by a 0.
#[test]
fn it_is_on_unless_a_nought_says_otherwise() {
    for on in [None, Some(&b""[..]), Some(&b"1"[..]), Some(&b"00"[..])] {
        assert!(super::loops::is_asked(on));
    }
    assert!(!super::loops::is_asked(Some(&b"0"[..])));
}

/// A test's line says how far a thing jumped, who had told of it, and how many of its parts did.
#[test]
fn a_line_says_what_jumped() {
    assert_eq!(word(1, 250, None), 250 << 7 | 1);
    assert_eq!(word(28, 326, Some(true)), 326 << 7 | 2 << 5 | 28);
    assert_eq!(word(900, 500, Some(false)), 500 << 7 | 1 << 5 | 31);
}
