//! When a thing of another shape is on its way, and when it stays.
use super::misfits::{STAYS, after};

/// `turns`: how many things each turn of a sector had refused. In which of them it is lost, the first one is 1.
fn lost_in(turns: &[u32]) -> (usize, usize) {
    let (mut row, mut lost, mut times) = (0, 0, 0);
    for (n, &refused) in turns.iter().enumerate() {
        let (now, is_lost) = after(row, refused);
        row = now;
        if is_lost {
            (lost, times) = (n + 1, times + 1);
        }
    }
    (lost, times)
}

/// One turn, and two in a row, are as the logs of games without a fault have them.
#[test]
fn a_part_on_its_way_is_not_lost() {
    assert_eq!(lost_in(&[0, 1, 0, 3, 1, 0, 1, 1, 0]), (0, 0));
    assert_eq!(lost_in(&[1, 1, 1, 0, 1, 1, 1]), (0, 0));
}

/// What stays is lost once, at `STAYS`, however long it goes on; and once more when it comes back.
#[test]
fn what_stays_is_lost_once() {
    assert_eq!(STAYS, 4);
    assert_eq!(lost_in(&[0, 1, 1, 1, 1, 1, 1, 1]), (5, 1));
    assert_eq!(lost_in(&[2, 1, 1, 5, 0, 1, 1, 1, 1]), (9, 2));
    assert_eq!(after(u32::MAX, 0), (0, false));
}
