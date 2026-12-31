//! Tests of what is kept of the ships' second bodies, and of the line of one that changed.
use x4::Cell;

use super::bare::{NEW, OWNED, Was, kept, words};

fn ship(key: u64, seen: u64, parts: u64) -> Was {
    Was { key, seen, record: 0x1000, parts, level: 7 }
}

/// What a ship was is found again, and one that was never seen has nothing to be held against.
#[test]
fn a_ship_is_held_against_what_it_was() {
    let list = [const { Cell::new(Was { key: 0, seen: 0, record: 0, parts: 0, level: 0 }) }; 32];
    assert_eq!(kept(&list, ship(5, 10, 11)), Some(Was::default()));
    assert_eq!(
        kept(&list, ship(37, 10, 3)),
        Some(Was::default()),
        "37 is put where 5 is, and goes one further"
    );
    assert_eq!(kept(&list, ship(5, 11, 1)), Some(ship(5, 10, 11)));
    assert_eq!(kept(&list, ship(37, 11, 3)), Some(ship(37, 10, 3)));
}

/// A ship that is gone makes room; one that is there does not.
#[test]
fn only_who_is_gone_makes_room() {
    let list = [const { Cell::new(Was { key: 0, seen: 0, record: 0, parts: 0, level: 0 }) }; 2];
    assert!(kept(&list, ship(2, 10, 1)).is_some() && kept(&list, ship(3, 10, 1)).is_some());
    assert_eq!(kept(&list, ship(4, 11, 1)), None, "both were there after the last step");
    assert_eq!(kept(&list, ship(3, 11, 1)), Some(ship(3, 10, 1)));
    assert_eq!(kept(&list, ship(4, 12, 1)), Some(Was::default()), "2 is gone, and 4 is new");
}

/// The four words of a line, and the two marks in the first.
#[test]
fn a_line_says_what_was_and_what_is() {
    let (was, mut now) = (ship(5, 10, 11), ship(5, 11, 1));
    now.level = 9;
    assert_eq!(words(was, now, false, [12, 10]), 0x000b_0001_0709_0c0a);
    now.record = 0x2000;
    assert_eq!(words(was, now, true, [12, 300]), (NEW | OWNED | 11) << 48 | 0x0001_0709_0cff);
}
