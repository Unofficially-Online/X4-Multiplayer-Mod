//! Which ships' floor plans are each PC's own.
extern crate std;

use std::boxed::Box;

use super::plans_apart::{Notes, ROOM};

/// THE FAULT: a ship came out of a sector with an owner, and its plan was taken for everybody's. It is noted, and so is what lies
/// in it; another ship is not.
#[test]
fn a_ship_that_came_out_of_an_owned_sector_is_noted_with_what_is_in_it() {
    let own = Box::new(Notes::new());
    assert_eq!(own.find([7, 8].into_iter()), None);
    assert_eq!(own.note(7), Some(false));
    assert_eq!(own.note(7), None, "once is enough");
    assert_eq!(own.find([5, 7].into_iter()), Some(true), "a room of it, asked for the first time");
    assert_eq!(own.find([7].into_iter()), Some(false));
    assert_eq!(own.find([5, 8, 0].into_iter()), None);
}

/// Behind an opening its plans are as all others, and it can be noted once more.
#[test]
fn an_opening_ends_it() {
    let own = Box::new(Notes::new());
    [3, 5, 9].into_iter().for_each(|ship| assert_eq!(own.note(ship), Some(false)));
    assert!(own.ends(5) && !own.ends(5) && !own.ends(4) && !own.ends(0));
    assert_eq!([3, 5, 9].map(|ship| own.find([ship].into_iter()).is_some()), [true, false, true]);
    assert_eq!(own.note(5), Some(false));
    assert_eq!(own.find([5].into_iter()), Some(true));
    own.clear();
    assert_eq!([3, 5, 9].map(|ship| own.find([ship].into_iter())), [None; 3]);
}

/// Where there is no room the oldest one goes, and that is said.
#[test]
fn the_oldest_goes_first() {
    let own = Box::new(Notes::new());
    assert!((1..=ROOM as u64).all(|ship| own.note(ship) == Some(false)));
    assert_eq!(own.note(ROOM as u64 + 1), Some(true));
    assert_eq!(
        [1, 2, ROOM as u64 + 1].map(|ship| own.find([ship].into_iter()).is_some()),
        [false, true, true]
    );
}
