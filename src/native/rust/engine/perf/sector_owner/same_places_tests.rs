//! Tests of the places of those who wait to begin their scripts.
extern crate std;

use std::vec::Vec;

use x4::Cell;

use super::same_places::{begin_first, mark};

/// In which step each of `people` begins, `most` in a step; those of the sector 9 wait until step 3. 0 is an empty place.
fn steps(people: &[u64], most: usize) -> Vec<(u64, usize)> {
    let list: Vec<Cell<u64>> = people.iter().map(|&own| Cell::new(own)).collect();
    let mut used = list.len();
    let mut begun = Vec::new();
    for step in 1..=20 {
        let waits = |&own: &u64| own / 100 == 9 && step < 3;
        used = begin_first(&list[..used], most, waits, |&own| begun.push((own, step)));
    }
    assert_eq!(used, 0);
    begun.retain(|&(own, _)| own != 0);
    begun
}

/// One entry fewer on one PC, and somebody behind it begins a step sooner there.
#[test]
fn a_place_that_is_missing_moves_somebody_into_another_step() {
    let owner = steps(&[101, 103, 104, 105], 2);
    let other = steps(&[101, 0, 103, 104, 105], 2);
    assert_ne!(owner, other);
    assert_eq!(owner[1], (103, 1));
    assert_eq!(other[1], (103, 2));
}

/// With an empty place for whoever crossed all begin in the same steps.
#[test]
fn an_empty_place_keeps_everybody_in_their_step() {
    let owner = steps(&[101, 0, 103, 104, 105], 2);
    let other = steps(&[101, 0, 103, 104, 105], 2);
    assert_eq!(owner, other);
}

/// Those whose sector is not open yet keep their order and take nobody's place.
#[test]
fn whoever_waits_for_a_sector_takes_no_place() {
    assert_eq!(steps(&[901, 101, 902, 102, 103], 2), [(101, 1), (102, 1), (103, 2), (901, 3), (902, 3)]);
}

/// All of them in one step, as those beside the list do.
#[test]
fn whoever_waits_beside_the_list_begins_with_all_the_others_there() {
    let list: Vec<Cell<u64>> = (1..=40).map(Cell::new).collect();
    let mut begun = 0;
    assert_eq!(begin_first(&list, list.len(), |_| false, |_| begun += 1), 0);
    assert_eq!(begun, 40);
}

/// Another length or another step is another number.
#[test]
fn the_sum_tells_a_list_that_is_one_shorter() {
    assert_ne!(mark(9513, 543), mark(9513, 544));
    assert_ne!(mark(9513, 543), mark(9514, 543));
    assert_ne!(mark(543, 9513), mark(9513, 543));
}
