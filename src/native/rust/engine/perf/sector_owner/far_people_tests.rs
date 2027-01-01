//! The way down to the people of far ships.
use super::far_people::{In, into};

/// A way where nobody asks for a floor.
fn by(from: In, is_space: bool, level: Option<i32>) -> Option<In> {
    into(from, is_space, level, || panic!("asked for a floor"))
}

/// A ship is near from 9 on, as X4 has it, in space as well as in a dock.
#[test]
fn a_ship_has_a_level_of_its_own() {
    for from in [In::Space, In::Near, In::Far] {
        assert_eq!(by(from, false, Some(8)), Some(In::Far));
        assert_eq!(by(from, false, Some(9)), Some(In::Near));
    }
    assert_eq!(by(In::Space, true, Some(4)), Some(In::Space));
}

/// The cockpit of a far ship is gone into, a gun of it is not, and no rock is asked for a floor.
#[test]
fn a_room_is_as_far_as_its_ship() {
    assert_eq!(into(In::Far, false, None, || true), Some(In::Far));
    assert_eq!(into(In::Near, false, None, || true), Some(In::Near));
    assert_eq!(into(In::Far, false, None, || false), None);
    assert_eq!(by(In::Space, false, None), None);
}
