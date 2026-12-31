//! Where a player on foot begins when their sector gets an owner.
use super::was_afoot::{Noted, place};

/// canopy427-0587: 11.5 m from the middle of the room in the step their sector got its owner.
#[test]
fn who_was_on_foot_begins_where_they_were() {
    let mut pose = [0.0; 16];
    pose[2] = -11.5;
    let noted = Some(Noted { tick: 883, room: 5, pose });
    assert_eq!(place(noted, 5, 883), Some(pose));
    assert_eq!(place(noted, 5, 884), Some(pose));
    assert_eq!(place(noted, 5, 885), None, "they sat meanwhile");
    assert_eq!(place(noted, 5, 882), None);
    assert_eq!(place(noted, 6, 883), None, "another room");
    assert_eq!(place(None, 5, 883), None, "who has just got up");
}
