//! Tests of who goes out of sight.
use super::persons::{Person, Stand, WALKS, WAY, is_old, pose_of};
use super::struck::Told;
use super::unseen::{Then, then, waits};

/// Whoever walks out of sight is told of for a minute and no longer.
#[test]
fn a_walker_is_told_of_for_a_minute() {
    assert!(waits(100.0, 100.0) && waits(100.0, 1_299.0));
    assert!(!waits(100.0, 1_300.0));
}

/// A word from before a send-off is old; one of the step of the send-off, which is said after it, is not.
#[test]
fn a_word_from_before_a_send_off_is_old() {
    assert!(is_old(99, Some(100.0)) && !is_old(100, Some(100.0)) && !is_old(99, None));
}

/// They stand where they were told to and look that way, upright.
#[test]
fn they_stand_as_they_were_told_to() {
    let told = Person { place: [1.0, 2.0, 3.0], turn: [0, 32_767], ..Person::NONE };
    let pose = pose_of(told).0;
    assert_eq!(pose[..3], [1.0, 2.0, 3.0]);
    assert_eq!([pose[4], pose[6], pose[9], pose[12], pose[14]], [0.0, 1.0, 1.0, -1.0, 0.0]);
    assert!(
        [WALKS, WAY].map(|state| Person { state, ..told }).iter().all(|own| own.walks()) && !told.walks()
    );
}

/// Who was told to stand and walks here still is put there too, though the walk moves them; whom a lift moves is not.
#[test]
fn a_walk_here_is_over_for_who_was_told_to_stand() {
    let here = |is_apart, walks| Stand { is_bare: true, is_apart, walks };
    for is_apart in [false, true] {
        assert!([false, true].iter().all(|&is_still| then(&here(is_apart, true), is_still) == Then::Ended));
    }
    assert_eq!(then(&here(true, false), true), Then::Put);
    assert_eq!(then(&here(true, false), false), Then::Left);
    assert_eq!(then(&here(false, false), false), Then::Laid);
}
