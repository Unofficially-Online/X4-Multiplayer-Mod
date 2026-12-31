//! Tests of the share of its hull a module works with for everybody.
use super::worn::{Shares, pack, split, unpack};

/// No module is gone.
fn none(_: u64) -> bool {
    false
}

/// A module works with the share it was told with last, in the sector it was told with; one nothing is told of is whole.
#[test]
fn a_module_works_with_what_was_told() {
    let all = Shares::<64>::new();
    assert_eq!(all.of(7, 100), 1.0);
    assert!(all.tell((7, 100, 0.5), none) && all.tell((8, 200, 0.25), none));
    assert_eq!((all.of(7, 100), all.of(8, 200)), (0.5, 0.25));
    assert_eq!((all.of(7, 200), all.of(7, 0), all.of(0, 100)), (1.0, 1.0, 1.0));
    // It is mended.
    assert!(all.tell((7, 100, 1.0), none));
    assert_eq!(all.of(7, 100), 1.0);
    all.forget(200);
    assert_eq!(all.of(8, 200), 1.0);
    assert!(!all.tell((0, 100, 0.5), none));
}

/// With no place left one that is gone gives its own; else it is said that there is none.
#[test]
fn a_module_that_is_gone_gives_its_place() {
    let all = Shares::<4>::new();
    assert!((1..=4).all(|module| all.tell((module, 100, 0.5), none)));
    assert!(!all.tell((5, 100, 0.25), none));
    assert!(all.tell((5, 100, 0.25), |module| module == 2));
    assert_eq!((all.of(5, 100), all.of(2, 100), all.of(3, 100)), (0.25, 1.0, 0.5));
}

/// A record says it bit by bit, and what is cut short is no record.
#[test]
fn a_record_says_the_shares() {
    let modules = [(0x3e_ea20, 0.7f32), (u64::MAX, 0.0)];
    let mut room = [0xaau8; 64];
    let bytes = pack(&mut room, modules.into_iter()).expect("room");
    assert_eq!(bytes, 4 + 2 * 12);
    let (told, rest) = split(&room).expect("two modules");
    assert_eq!((told.len(), rest.len()), (bytes - 4, room.len() - bytes));
    assert!(unpack(told).eq(modules));
    assert!(split(&room[..bytes - 1]).is_none() && split(&room[..3]).is_none());
    assert_eq!(pack(&mut room[..20], modules.into_iter()), None);
    let nothing = pack(&mut room, core::iter::empty()).expect("room for a count");
    assert_eq!(split(&room[..nothing]).map(|(told, rest)| (told.len(), rest.len())), Some((0, 0)));
}
