//! Which builds need a dock, what a macro of a ship is, and that a tie on its way keeps nobody waiting.
extern crate std;

use super::berths::{is_ship, needs_dock};
use super::lacks::{Did, is_refused, lacking, refused};
use super::records::{BEGIN, BERTH, DOORS, Queue, Record};

/// A new ship needs one, and one that waits outside the world; one that is there, one in work and other builds do not. X4's
/// states: 0 stands, 1 a wreck, 2 in work (its `IsComponentOperational`, `..Wrecked` and `..Construction` ask for these).
#[test]
fn a_ship_that_is_made_needs_a_dock() {
    assert!(needs_dock(1, None));
    assert!(
        needs_dock(1, Some((0, false)))
            && needs_dock(1, Some((1, false)))
            && !needs_dock(1, Some((0, true)))
            && !needs_dock(1, Some((2, false)))
    );
    assert!((2..=6).all(|work| !needs_dock(work, None)));
}

/// X4's classes of ships are seven (MEASURED in its table, the same on 9.00 and 634655); a dock and a module are none.
#[test]
fn a_macro_of_a_ship() {
    let ships: std::vec::Vec<u32> = (0..0x100).filter(|&class| is_ship(class)).collect();
    assert_eq!(ships, [0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x60, 0x75]);
}

/// Ties, cuts and ends have one door, and a slot such a record is about can be given a build: they are done in their order.
#[test]
fn a_tie_on_its_way_keeps_no_build_back() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&BERTH)).count(), 1);
    let queue = std::boxed::Box::new(Queue::new());
    assert!(queue.add(Record { kind: BERTH, numbers: [7, 8, 1, 0, 0, 0, 0, 100] }, 100));
    assert!(!queue.has(7) && !queue.has(8));
}

/// A build X4 did not begin is known by its slot and step, and its task is not on its way because of that.
#[test]
fn a_build_that_was_refused_is_named() {
    let told = [7, 9, 0, 1, 5, 0, 0, 100];
    let no = refused(7, 100);
    assert!(is_refused(&no) && !is_refused(&told) && !is_refused(&lacking(&told)));
    let took = Did::<2>::new();
    took.add(told[0], told[7]);
    assert!(took.has(no[0], no[7]));
    let queue = std::boxed::Box::new(Queue::new());
    assert!(queue.add(Record { kind: BEGIN, numbers: no }, 101));
    assert!(queue.has(7) && !queue.has(9) && !queue.has(5));
}
