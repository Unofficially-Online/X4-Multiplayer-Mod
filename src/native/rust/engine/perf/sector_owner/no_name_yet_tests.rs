//! Who has no name yet and is one PC's own is numbered apart, but for the red game.
use super::no_name_yet::{Numbered, how};

#[test]
fn one_pc_s_own_are_numbered_apart() {
    assert_eq!(how(true, true), Numbered::Apart);
    assert_eq!(how(false, true), Numbered::Together);
    assert_eq!(how(true, false), Numbered::Together);
}
