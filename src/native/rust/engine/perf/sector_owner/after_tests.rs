//! Tests of which ship that has crossed is read next.
use x4::Cell;

use super::after::{Crossed, next};

/// The one that is due longest goes first, by its key when two are; each some times, and none before its time.
#[test]
fn ships_are_read_in_turn() {
    let ship = |key, at, read| Cell::new(Crossed { key, at, read });
    let all = [ship(7, 100, 0), ship(5, 100, 0), ship(9, 60, 1), ship(3, 1, 5), ship(0, 0, 0)];
    assert_eq!(next(&all, 99), None);
    assert_eq!(next(&all, 100), Some(2));
    all[2].set(Crossed { key: 9, at: 60, read: 2 });
    assert_eq!([107, 108].map(|tick| next(&all, tick)), [None, Some(1)]);
    assert_eq!(all[3].get().due(), None, "it was read often enough");
    assert_eq!(all[4].get().due(), None, "there is none");
}
