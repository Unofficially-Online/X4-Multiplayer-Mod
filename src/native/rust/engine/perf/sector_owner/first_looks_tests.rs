//! When a radar's first look behind an opening is written down, and how.
extern crate std;

use x4::Row;

use super::first_looks::{
    GETS, HAS_SECTOR, HAS_ZONE, Hangs, INSIDE, LISTED, LOSES, Look, OLD, REACHED, is_ready, write,
};
use super::knew;

/// A radar that looked in the twelfth step and saw three it had not known.
const LOOKED: Look = Look {
    runtime: 5,
    key: 0x8f1e9,
    sector: 0x9f3,
    opened: 1_833,
    began: Hangs { zone: 0x1c4f3, near: 9, marks: HAS_SECTOR | LOSES },
    then: Hangs { zone: 0x1c4f3, near: 9, marks: HAS_SECTOR | HAS_ZONE },
    after: Some(12),
    news: 3,
    is_done: true,
};

fn written(own: Look) -> std::string::String {
    let mut out = [0u8; 256];
    let mut row = Row::begin(&mut out);
    write(&mut row, &own);
    let length = row.len();
    std::string::String::from_utf8(out[..length].to_vec()).unwrap()
}

/// Every radar of an opening is written in one step: when X4 has had its time with all of them.
#[test]
fn an_opening_is_written_when_all_were_waited_for() {
    let last = LOOKED.opened + knew::LOOKS_WITHIN;
    assert!(!is_ready(&LOOKED, LOOKED.opened) && !is_ready(&LOOKED, last));
    assert!(is_ready(&LOOKED, last + 1) && is_ready(&LOOKED, last + 500));
}

/// The marks are eight of their own, and a line says which of them there were at the opening and at the look.
#[test]
fn a_line_has_the_opening_and_the_look() {
    assert_eq!(HAS_SECTOR + HAS_ZONE + GETS + LOSES, 15);
    assert_eq!(LISTED + REACHED + OLD + INSIDE, 240);
    assert_eq!(written(LOOKED), " 8f1e9:1c4f3/9/9:12/1c4f3/9/3/3");
    // It hangs on something in the zone, whose published list is old and does not have it.
    let old = Hangs { marks: HAS_SECTOR | HAS_ZONE | REACHED | OLD | INSIDE, ..LOOKED.then };
    assert_eq!(written(Look { then: old, ..LOOKED }), " 8f1e9:1c4f3/9/9:12/1c4f3/9/227/3");
    // Waited for in vain,
    let still = Look { after: None, news: 0, ..LOOKED };
    assert_eq!(written(still), " 8f1e9:1c4f3/9/9:-/1c4f3/9/3/0");
    // and gone, or its sector has an owner again.
    assert_eq!(written(Look { is_done: false, ..still }), " 8f1e9:1c4f3/9/9:?");
}

/// The longest line has room in what the row keeps for it.
#[test]
fn the_longest_line_fits() {
    let most = Hangs { zone: u64::MAX, near: u8::MAX, marks: u8::MAX };
    let own =
        Look { key: u64::MAX, began: most, then: most, after: Some(u16::MAX), news: u16::MAX, ..LOOKED };
    assert!(written(own).len() < 100);
}
