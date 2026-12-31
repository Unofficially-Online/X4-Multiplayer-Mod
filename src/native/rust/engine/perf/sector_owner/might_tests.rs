//! Tests of what weapons do in a second for everybody.
extern crate std;

use std::vec::Vec;

use super::might::{ASKED, Might, TOLD_BYTES, covers, is_news, pack, split, unpack, which};
use super::struck::{Kept, Told};

/// A ship with guns, launchers and turrets that do so much.
fn ship(guns: f64, launchers: f64, turrets: f64) -> Might {
    Might([guns + launchers + turrets, guns, launchers, turrets].map(f64::to_bits))
}

/// THE RED GAME, near16-long, step 21,357: a ship shot its missiles on its owner's PC. A shot is no news; that the last one is
/// gone is, and that there are some again. Until a record has told it, every PC goes by what was told before.
#[test]
fn the_last_missile_is_news_and_a_shot_is_none() {
    let (armed, empty) = (ship(100.0, 400.0, 0.0), ship(100.0, 0.0, 0.0));
    let all = |own: Might| own.0[0];
    assert!(!is_news(Some(armed), all(armed)));
    assert!(is_news(Some(armed), all(empty)) && is_news(Some(empty), all(armed)));
    let kept = Kept::<Might, 64>::new();
    assert!(kept.tell((7, 100, armed), |_| false));
    assert_eq!(kept.of(7, 100), armed);
    assert!(kept.tell((7, 100, empty), |_| false));
    assert_eq!((kept.of(7, 100), kept.of(7, 200)), (empty, Might::NONE));
}

/// What nothing is told of can do nothing: an unarmed thing is no news, an armed one is.
#[test]
fn most_things_have_no_weapon() {
    assert!(!is_news(None, Might::NONE.0[0]));
    assert!(is_news(None, ship(0.0, 0.0, 20.0).0[0]));
    assert_eq!(ship(0.0, 0.0, 0.0), Might::NONE, "nothing in X4's numbers is nothing here");
}

/// `dps.all`, `dps.lasers.all`, `dps.missiles.all` and `dps.turrets.all` are told; one side's turrets, one group, a target and
/// a bare `dps` are not.
#[test]
fn four_questions_are_told() {
    let [lasers, missiles, turrets, all] = [0x33b, 0x399, 0x527, 0x20].map(Some);
    assert_eq!(which(&[all]), Some(0));
    assert_eq!([lasers, missiles, turrets].map(|own| which(&[own, all])), [Some(1), Some(2), Some(3)]);
    let [primary, for_target] = [0x415, 0x18c].map(Some);
    assert_eq!([lasers, turrets, primary, None].map(|own| which(&[own])), [None; 4]);
    assert_eq!([primary, for_target, None].map(|own| which(&[turrets, own])), [None; 3]);
    assert_eq!(
        (which(&[all, all]), which(&[primary, all]), which(&[None, all]), which(&[])),
        (None, None, None, None)
    );
    assert!(covers(ASKED) && !covers(0x20) && !covers(0x1f4));
}

/// A record says it bit by bit, and what is cut short is no record.
#[test]
fn a_record_says_what_weapons_do() {
    let things = [(0x3e_ea20, ship(120.5, 0.1, 7.0)), (u64::MAX, Might::NONE)];
    let mut room = [0xaau8; 96];
    let bytes = pack(&mut room, things.into_iter()).expect("room");
    assert_eq!((bytes, TOLD_BYTES), (4 + 2 * 40, 40));
    let (told, rest) = split(&room).expect("two things");
    assert_eq!((told.len(), rest.len()), (bytes - 4, room.len() - bytes));
    assert_eq!(unpack(told).collect::<Vec<_>>(), things);
    assert!(split(&room[..bytes - 1]).is_none() && split(&room[..3]).is_none());
    assert_eq!(pack(&mut room[..50], things.into_iter()), None);
}
