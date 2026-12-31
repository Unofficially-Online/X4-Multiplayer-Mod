//! Which sector has a look at its ships in which step behind its opening.
use x4::Cell;

use super::opened::{AFTER, drops, due, one};

/// Each has one look for each time, never two for one, and the first that opened comes first.
#[test]
fn each_has_its_looks() {
    let list = [(7, 100, 0), (5, 100, 0)].map(Cell::new);
    assert_eq!(due(&list, 100), None); // the step it opened in: nobody has worked it out yet
    assert_eq!([(); 3].map(|()| due(&list, 101)), [Some((7, 1)), Some((5, 1)), None]);
    assert_eq!(due(&list, 107), None);
    assert_eq!([(); 3].map(|()| due(&list, 108)), [Some((7, 8)), Some((5, 8)), None]);
    assert_eq!(due(&list[1..], 132), Some((5, 32)));
    assert_eq!(due(&list[1..], 500), None);
    assert_eq!(list[1].get().2, AFTER.len());
}

/// One that waited has one look for all that were due, and the rest as ever.
#[test]
fn one_look_for_all_that_were_due() {
    let list = [Cell::new((7, 100, 0))];
    assert_eq!(due(&list, 110), Some((7, 10)));
    assert_eq!([due(&list, 111), due(&list, 131)], [None; 2]);
    assert_eq!(due(&list, 140), Some((7, 40)));
    assert_eq!(due(&list, 141), None);
}

/// One that goes leaves the others in their order.
#[test]
fn the_others_keep_their_order() {
    let list = [(7, 1, 0), (5, 1, 3), (6, 2, 1)].map(Cell::new);
    assert_eq!(drops(&list, |own| own.2 >= AFTER.len()), 2);
    assert_eq!([list[0].get().0, list[1].get().0], [7, 6]);
}

/// Another place, ship or number is another one.
#[test]
fn every_part_counts() {
    let all = [one(1, 2, 3), one(2, 1, 3), one(1, 3, 2), one(1, 2, 4)];
    assert!((1..4).all(|n| !all[..n].contains(&all[n])));
}
