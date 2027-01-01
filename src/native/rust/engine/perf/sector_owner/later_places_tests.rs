//! When a ship that is told to die later goes to where its owner has it.
use super::later_places::{is_due, is_over, is_soon};

/// Drones of a ship that is gone end within seconds and say their place; a wreck's half hour does not.
#[test]
fn only_a_near_death_says_its_place() {
    assert!(is_soon(4_819.077, 4_817.427));
    assert!(is_soon(4_817.0, 4_817.427), "its time is over");
    assert!(!is_soon(6_619.077, 4_819.077));
}

/// The ship goes there before X4 ends it, in the step or two before, and one whose time is over goes at once.
#[test]
fn it_goes_there_before_its_time() {
    let step = 0.05;
    let first = (0..100).map(|i| 4_817.427 + f64::from(i) * step).find(|&now| is_due(4_819.077, now, step));
    let ahead = 4_819.077 - first.unwrap();
    assert!(ahead > step && ahead <= 2.0 * step + 1e-9, "{ahead}");
    assert!(is_due(4_817.0, 4_817.427, step));
    assert!(!is_due(4_819.077, 4_818.9, step));
    assert!(!is_over(4_819.077, 4_819.05) && is_over(4_819.077, 4_819.1), "it stays there until then");
}
