//! What a sector that opens holds back until X4 has looked at it.
use x4::Cell;

use super::just_open::{is_held, kept, looks_through};

/// A sector X4 has looked at goes, one that opened later stays, in its order.
#[test]
fn what_was_looked_at_goes() {
    let list = [(7, 1), (5, 2), (6, 1), (4, 2)].map(Cell::new);
    assert_eq!(kept(&list, |own| own.1 >= 2), 2);
    assert_eq!((list[0].get(), list[1].get()), ((5, 2), (4, 2)));
    assert_eq!(kept(&list[..2], |_| false), 0);
}

/// Something with a key nothing was told of came in since, and its event is the same everywhere; a drone made under an owner has
/// none.
#[test]
fn only_what_came_in_is_heard() {
    assert!(is_held(true, true) && is_held(true, false) && is_held(false, false));
    assert!(!is_held(false, true));
}

/// The crew of 12d7a6: told 9, 9 on both PCs behind the look. Somebody near means its rooms are looked at, a zone's ships are not.
#[test]
fn a_ship_somebody_is_near_to_is_looked_through() {
    assert!(looks_through(9, 9, false) && looks_through(5, 7, false) && looks_through(9, 5, false));
    assert!(!looks_through(7, 7, false) && !looks_through(5, 7, true) && !looks_through(9, 9, true));
}
