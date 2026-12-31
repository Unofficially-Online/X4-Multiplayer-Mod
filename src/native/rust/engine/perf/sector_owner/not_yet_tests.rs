//! A build that is not to begin yet: who lets it.
use super::not_yet::{forget, given, goes, is_any, opens, waits};

/// Recorded game E, kit 0539, step 9,315: a station is taken down when its wares are moved over, and on the PC without the sector
/// it was at once. All in one test, for the list is the session's own.
#[test]
fn a_build_waits_for_its_owners_word() {
    forget();
    // the record of 9,315 says "not at once": no PC begins it, and no script that every PC runs does
    assert!(!given(0x72ad7, false) && is_any() && waits(0x72ad7) && waits(0x72ad7));
    // any other build begins in the step of its record, and is looked at as ever
    assert!(given(0x4b155, true) && !waits(0x4b155));
    // that of 9,406 says "at once"
    assert!(given(0x72ad7, true) && !waits(0x72ad7) && !is_any());
    // or the time is over, and the owner's look tells its first stage
    assert!(!given(0x72ad7, false) && !given(0x72ad7, false));
    goes(0x72ad7);
    goes(0x72ad7);
    assert!(!waits(0x72ad7) && !is_any());
    // the sector is everybody's: X4's first look at the station lets it begin on every PC, once, and no other one
    assert!(!given(0x72ad7, false) && !given(0x9aed9, false));
    assert!(!opens(0x4b155) && opens(0x72ad7) && !opens(0x72ad7));
    assert!(!waits(0x72ad7) && waits(0x9aed9));
    forget();
    assert!(!is_any());
}
