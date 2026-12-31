//! What C says of ships in a highway's scene.
use super::tunnels::{all, did, ends, forget};

/// Each kind has its counter; a number that is no kind counts nowhere, and a new session begins at 0.
#[test]
fn each_kind_is_counted_by_itself() {
    forget();
    [0, 3, 3, 4].into_iter().for_each(did);
    [-1, 8, i32::MAX].into_iter().for_each(did);
    assert_eq!(all(), [1, 0, 0, 2, 1, 0, 0, 0]);
    // A ship in a scene that is gone; and those let out of one that goes, with a player there still.
    did(5);
    [true, false, true].into_iter().for_each(ends);
    assert_eq!(all(), [1, 0, 0, 2, 1, 1, 2, 0]);
    // X4 had put one back into a scene that was hung where its owner told it.
    did(7);
    assert_eq!(all(), [1, 0, 0, 2, 1, 1, 2, 1]);
    forget();
    assert_eq!(all(), [0; 8]);
}
