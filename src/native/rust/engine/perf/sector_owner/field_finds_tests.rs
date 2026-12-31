//! Which rocks of fields the searches of all PCs find.
use super::field_finds::{Finds, of_a_rock};
use crate::determinism::creation::world_created;

/// The rock that stood on the owner's PC all the time and the one the other PC made anew are found alike: a search asks for its
/// name, not for its number. With an owner no PC finds either.
#[test]
fn a_rock_is_found_by_its_place() {
    assert_eq!(of_a_rock(true, true, || false), Finds::Rock);
    assert_eq!(of_a_rock(true, false, || unreachable!()), Finds::None);
    assert_eq!(of_a_rock(false, false, || unreachable!()), Finds::None);
    // Without such a name it goes by its number, as every other thing.
    assert_eq!(of_a_rock(false, true, || unreachable!()), Finds::ByNumber);
}

/// Right behind an opening one PC may have a rock the other makes only some steps later: no PC's script gets one then.
#[test]
fn none_is_found_right_behind_an_opening() {
    assert_eq!(of_a_rock(true, true, || true), Finds::None);
}

/// A rock's name says that it goes by its place; one that came with the save or was made in some step does not.
#[test]
fn a_name_says_that_it_is_a_place() {
    assert!(world_created::is_by_place(world_created::by_place(0x1234_5678)));
    assert!(!world_created::is_by_place(world_created::CREATED_BIT | 7));
    assert!(!world_created::is_by_place(0x7cde9));
}
