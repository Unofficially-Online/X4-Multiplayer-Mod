//! Tests of when somebody whom a script has put somewhere counts as moved.
use x4::Cell;

use super::put_stays::Pose;
use super::who_moved::{NOBODY, Stood, is_moved, kept, word};

fn pose(x: u32) -> Pose {
    let mut own = [0; 16];
    own[0] = x;
    own
}

fn put(runtime: u64, put: f64, x: u32) -> Stood {
    Stood { runtime, put, parent: 7, pose: Some(pose(x)) }
}

/// canopy427-0587: put in 890, and in 899 back where a put of 884 had been, without another one.
#[test]
fn who_stands_otherwise_without_a_put_was_moved() {
    assert!(is_moved(&put(5, 890.0, 2), &put(5, 890.0, 1)));
    assert!(!is_moved(&put(5, 890.0, 2), &put(5, 890.0, 2)));
    assert!(!is_moved(&put(5, 884.0, 1), &put(5, 890.0, 2)), "a script did that");
    assert!(!is_moved(&NOBODY, &put(5, 890.0, 2)), "seen for the first time");
    let mut elsewhere = put(5, 890.0, 2);
    elsewhere.parent = 8;
    assert!(is_moved(&put(5, 890.0, 2), &elsewhere));
}

/// One who walks counts as they set off and as they stand again, and not in between.
#[test]
fn a_walk_is_two_lines() {
    let walks = Stood { pose: None, ..put(5, 890.0, 0) };
    assert!(is_moved(&put(5, 890.0, 2), &walks) && is_moved(&walks, &put(5, 890.0, 3)));
    assert!(!is_moved(&walks, &walks));
    assert_eq!(word(None), 0);
    assert_ne!(word(Some(&pose(1))), word(Some(&pose(2))));
}

/// Who was put long ago makes room for another one.
#[test]
fn only_an_old_put_makes_room() {
    let list = [const { Cell::new(NOBODY) }; 2];
    assert_eq!(kept(&list, put(5, 100.0, 1), 50.0), Some(NOBODY));
    assert_eq!(kept(&list, put(6, 200.0, 1), 50.0), Some(NOBODY));
    assert_eq!(kept(&list, put(5, 100.0, 2), 90.0), Some(put(5, 100.0, 1)));
    assert_eq!(kept(&list, put(7, 210.0, 1), 90.0), None);
    assert_eq!(kept(&list, put(7, 210.0, 1), 150.0), Some(NOBODY), "5 was put before 150");
    assert_eq!(kept(&list, put(6, 200.0, 1), 150.0), Some(put(6, 200.0, 1)));
}
