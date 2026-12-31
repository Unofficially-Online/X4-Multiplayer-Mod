//! What crossed is kept until X4 has looked at it.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Cell;

use super::crossed::{Known, add, keep, mark};

/// Things have their places in the order they crossed in, and one without a place changes nothing.
#[test]
fn a_full_list_stays_as_it_is() {
    let list: [Cell<Known>; 2] = [const { Cell::new((0, 0, 0)) }; 2];
    let used = AtomicUsize::new(0);
    [(7, 9, 1), (5, 7, 1), (6, 5, 2)].into_iter().for_each(|own| add(&list, &used, own));
    assert_eq!((used.load(Relaxed), list[0].get(), list[1].get()), (2, (7, 9, 1), (5, 7, 1)));
}

/// What is raised goes, what crossed later stays, in its order.
#[test]
fn only_what_is_due_goes() {
    let all = [(7, 9, 1), (5, 7, 2), (6, 5, 1), (4, 7, 2)];
    let list: [Cell<Known>; 4] = all.map(Cell::new);
    let used = AtomicUsize::new(all.len());
    keep(&list, &used, |own| own.2 >= 2);
    assert_eq!((used.load(Relaxed), list[0].get(), list[1].get()), (2, (5, 7, 2), (4, 7, 2)));
}

/// The number tells another level before from another one now: either parts the PCs.
#[test]
fn both_levels_count() {
    assert_ne!(mark(9, 3, 7, 5), mark(9, 3, 5, 7));
    assert_ne!(mark(9, 3, 7, 5), mark(9, 3, 7, 7));
    assert_ne!(mark(9, 3, 7, 5), mark(8, 3, 7, 5));
    assert_eq!(mark(9, 3, 7, 5), mark(9, 3, 7, 5));
}
