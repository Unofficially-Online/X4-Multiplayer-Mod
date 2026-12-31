//! Which world a step behind an end is in.
use super::stopped::same_world;

/// The world stands still or goes on for a moment while X4 leaves it; another save's time is another one.
#[test]
fn another_worlds_scripts_run() {
    assert!(same_world(4_702.21, 4_702.21));
    assert!(same_world(4_702.21, 4_710.0));
    assert!(!same_world(4_702.21, 4_702.2));
    assert!(!same_world(4_702.21, 0.0));
    assert!(!same_world(4_702.21, 5_000.0));
    assert!(!same_world(4_702.21, f64::NAN));
}
