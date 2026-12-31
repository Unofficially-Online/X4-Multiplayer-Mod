//! What is told of the small rooms at the docks, and when they are made and taken without being told.
use x4::Cell;

use super::news;
use super::props::{CODE, EACH, Inputs, Ships, Told, WORDS, lacks};
use super::values::{Reader, Writer};

/// What the owner's X4 went by.
const INPUTS: Inputs = Inputs { sector: [0.25, -1.0], full: 0.625, flags: 0x1a, dice: 0x1234_5678_9abc_def0 };

/// The names of things are their numbers here.
fn key(runtime: u64) -> Option<u64> {
    Some(runtime)
}

/// What the owner writes the others read, to the last bit, and one piece of news has room for as many as are put into it.
#[test]
fn what_is_told_comes_over() {
    let room = [const { Cell::new(0) }; news::WORDS];
    let mut out = Writer::new(&room, key, |_| ());
    out.word(0); // the length
    out.word(CODE);
    out.word(EACH as u32);
    let own = |at: usize| Told { module: 1 << 40 | at as u64, makes: (at % 3 != 0).then_some(INPUTS) };
    (0..EACH).for_each(|at| own(at).write(&mut out));
    assert_eq!(out.end(), Some(3 + EACH * WORDS));

    let mut bytes = [0; news::WORDS * 4];
    for (to, word) in bytes.chunks_exact_mut(4).zip(&room) {
        to.copy_from_slice(&word.get().to_le_bytes());
    }
    let mut from = Reader(&bytes[12..(3 + EACH * WORDS) * 4]);
    for at in 0..EACH {
        assert_eq!(Told::read(&mut from), Some(own(at)));
    }
    assert_eq!(Told::read(&mut from), None);
}

/// Near a player a module gets them when it has none; far from everybody they go when there are some.
#[test]
fn a_settled_place_has_them_where_somebody_is_near() {
    assert_eq!((lacks(9, false), lacks(11, false)), (Some(true), Some(true)));
    assert_eq!((lacks(8, true), lacks(1, true)), (Some(false), Some(false)));
    assert_eq!((lacks(9, true), lacks(8, false)), (None, None));
}

/// A ship settles in the step that was said last, once, and not before.
#[test]
fn a_ship_settles_once() {
    let ships = Ships::<2>::new();
    assert!(ships.wait(7, 100) && ships.wait(8, 50) && !ships.wait(9, 50));
    assert!(ships.wait(7, 20)); // X4 looks at it anew: it need not wait so long
    assert!(ships.has(7) && ships.has(8) && !ships.has(9) && !ships.has(0));
    assert_eq!((ships.next(19), ships.next(20), ships.next(49)), (None, Some(7), None));
    assert!(!ships.has(7) && ships.is_any() && ships.wait(9, 30));
    assert_eq!((ships.next(50), ships.next(50), ships.next(50)), (Some(9), Some(8), None));
    assert!(!ships.is_any());
}

/// Another session begins with nobody waiting.
#[test]
fn nobody_waits_in_a_new_session() {
    let ships = Ships::<2>::new();
    assert!(ships.wait(7, 100));
    ships.clear();
    assert!(!ships.is_any() && !ships.has(7) && ships.next(1_000).is_none());
}
