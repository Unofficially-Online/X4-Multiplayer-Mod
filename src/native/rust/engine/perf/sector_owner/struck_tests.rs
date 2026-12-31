//! Tests of when a thing was attacked last for everybody.
extern crate std;
use std::vec::Vec;

use x4::lockstep;

use super::struck::{Times, covers, pack, split, unpack};

/// No thing is gone.
fn none(_: u64) -> bool {
    false
}

/// The time is the one told last, in the sector it was told with; without one the thing never was attacked.
#[test]
fn a_thing_was_attacked_when_it_was_told() {
    let all = Times::<64>::new();
    assert_eq!(all.of(7, 100), -1.0);
    assert!(all.tell((7, 100, 512.25), none) && all.tell((8, 200, 9.5), none));
    assert_eq!((all.of(7, 100), all.of(8, 200)), (512.25, 9.5));
    assert_eq!((all.of(7, 200), all.of(7, 0), all.of(0, 100)), (-1.0, -1.0, -1.0));
    assert!(all.tell((7, 100, 600.0), none));
    assert_eq!(all.of(7, 100), 600.0);
    // It goes into another sector, and one sector is nobody's again.
    all.left(7);
    assert!(all.tell((7, 200, 600.0), none));
    assert_eq!((all.of(7, 100), all.of(7, 200)), (-1.0, 600.0));
    all.forget(200);
    assert_eq!((all.of(7, 200), all.of(8, 200)), (-1.0, -1.0));
    assert!(!all.tell((0, 100, 1.0), none));
}

/// One sector's things by the marks are those a look at every place finds, in its order, whatever came, went or ended.
#[test]
fn the_marks_find_a_sector_s_things() {
    let all = Times::<1024>::new();
    let (mut word, mut told) = (1, 0);
    for round in 0..4_000u64 {
        word = lockstep::mix(word ^ round);
        let (thing, sector) = (word % 600 + 1, (word >> 20) % 300 + 1);
        match word >> 60 {
            0..=11 => told += u32::from(all.tell((thing, sector, round as f64), none)),
            12..=14 => all.left(thing),
            _ => all.forget(sector),
        }
        if round % 16 == 0 {
            for sector in [sector, sector + 1, 0] {
                let looked: Vec<_> = all.some(0..1024).filter(|own| own.1 == sector).collect();
                assert_eq!(all.of_sector(sector, true).collect::<Vec<_>>(), looked);
                assert_eq!(all.of_sector(sector, false).collect::<Vec<_>>(), looked);
            }
        }
    }
    assert!(told > 2_000 && all.some(0..1024).count() > 100);
    all.clear();
    assert!((0..=301).all(|sector| all.of_sector(sector, true).next().is_none()));
}

/// Things told anew or left while one goes through them are met once each, as at a look at every place.
#[test]
fn a_look_by_marks_goes_on_while_things_go() {
    for by_marks in [true, false] {
        let all = Times::<1024>::new();
        assert!((1..=200).all(|thing| all.tell((thing, 100, 5.0), none)));
        let mut met = 0;
        for (thing, _, time) in all.of_sector(100, by_marks) {
            met += 1;
            if thing % 2 == 0 { all.left(thing) } else { assert!(all.tell((thing, 200, time), none)) }
        }
        assert_eq!((met, all.of_sector(100, by_marks).count()), (200, 0));
        assert_eq!(all.of_sector(200, by_marks).count(), 100);
    }
}

/// With no place left one that is gone gives its own; else it is said that there is none.
#[test]
fn a_thing_that_is_gone_gives_its_place() {
    let all = Times::<4>::new();
    assert!((1..=4).all(|thing| all.tell((thing, 100, 5.0), none)));
    assert!(!all.tell((5, 100, 6.0), none));
    assert!(all.tell((5, 100, 6.0), |thing| thing == 2));
    assert_eq!((all.of(5, 100), all.of(2, 100), all.of(3, 100)), (6.0, -1.0, 5.0));
}

/// A record says it bit by bit, and what is cut short is no record.
#[test]
fn a_record_says_the_times() {
    let things = [(0x3e_ea20, 1234.567_891), (u64::MAX, -1.0)];
    let mut room = [0xaau8; 64];
    let bytes = pack(&mut room, things.into_iter()).expect("room");
    assert_eq!(bytes, 4 + 2 * 16);
    let (told, rest) = split(&room).expect("two things");
    assert_eq!((told.len(), rest.len()), (bytes - 4, room.len() - bytes));
    assert!(unpack(told).eq(things));
    assert!(split(&room[..bytes - 1]).is_none() && split(&room[..3]).is_none());
    assert_eq!(pack(&mut room[..24], things.into_iter()), None);
}

/// Only the time of the last attack is asked here.
#[test]
fn only_the_time_is_covered() {
    assert!(covers(0x340) && !covers(0x33f) && !covers(0));
}
