//! Which ships have a test's lines of what is left over behind a put, and what stands in the line of a shield group.
use x4::Cell;

use super::left_over::{is_late, line_of};

#[test]
fn a_ship_has_lines_for_some_time_behind_its_put() {
    let ships = [(7, 100), (9, 400), (0, 0)].map(Cell::new);
    assert!(is_late(&ships, 7, 100) && is_late(&ships, 7, 300));
    assert!(!is_late(&ships, 7, 301), "that put is long over");
    assert!(is_late(&ships, 9, 460) && !is_late(&ships, 8, 460));
    assert!(!is_late(&ships, 0, 1), "nobody has no key");
}

#[test]
fn a_groups_line_has_its_name_apart() {
    assert_eq!(line_of(&[1, 2, 3, 4, 5, 6, 7]), (3, [1, 2, 4, 5, 6, 7, 0, 0]));
}
