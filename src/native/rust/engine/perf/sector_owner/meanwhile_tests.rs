//! Tests of a player's ship that is told ahead.
use super::meanwhile::is_ripe;

/// It is told one small record's trip behind the ends of the sector's last people, so that it is as fresh as may be, and not by
/// ends that are long over.
#[test]
fn a_ship_is_told_a_trip_behind_the_ends() {
    let told_in = |now| is_ripe(1_505, 17, now);
    assert!(!told_in(1_505) && !told_in(1_521));
    assert!(told_in(1_522) && told_in(1_600));
    assert!(!told_in(3_000), "that hand-over is over, or was called off");
}

/// Where nobody's scripts ended yet it waits as ever.
#[test]
fn nobody_is_told_before_the_people_have_ended() {
    assert!((0..400).all(|now| !is_ripe(0, 0, now)));
    assert!((0..400).all(|now| !is_ripe(0, 17, now)));
}
