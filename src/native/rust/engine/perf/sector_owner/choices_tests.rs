//! Whose choice is one PC's. X4's own part runs in the game only.
use super::asks::NAME;
use super::choices::{chooses, nameless};

#[test]
fn only_the_script_that_forgets_its_order_leaves_it_to_one_pc() {
    let named = |text: &str| {
        let mut name = [0; NAME];
        name[..text.len()].copy_from_slice(text.as_bytes());
        name
    };
    // One for each faction, all of the same library; a mod's own copy of it bears the same name.
    assert!(chooses(&named("FactionLogic.Process_Ships")));
    assert!(!chooses(&named("FactionLogic.Reset_Process_Ships")));
    assert!(!chooses(&named("Showcases.Build")));
    assert!(!chooses(&named("")));
    // A name that fills its room has no end mark.
    let mut full = [b'x'; NAME];
    full[NAME - 14..].copy_from_slice(b".Process_Ships");
    assert!(chooses(&full));
}

/// An order that could not be told says what in it had no name.
#[test]
fn what_has_no_name_is_said() {
    assert_eq!(nameless([Some(7), Some(8), Some(9)]), 0);
    assert_eq!(nameless([None, Some(8), Some(9)]), 1);
    assert_eq!(nameless([Some(7), None, None]), 6);
}
