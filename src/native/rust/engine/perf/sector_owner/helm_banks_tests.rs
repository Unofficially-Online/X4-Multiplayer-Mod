//! What is said of the banks of players' autopilots.
use super::helm_banks::{all, forget, put};

/// The sum goes by what was told and by its order, the rest is added up, and another session begins at nothing.
#[test]
fn what_was_told_shows() {
    forget();
    put([1, 1, 0], 5);
    let [ships, others, left, first] = all();
    assert_eq!([ships, others, left], [1, 1, 0]);
    put([2, 0, 3], 6);
    let [ships, others, left, both] = all();
    assert_eq!([ships, others, left], [3, 1, 3]);
    assert_ne!(first, both);
    forget();
    put([2, 0, 0], 6);
    put([1, 0, 0], 5);
    assert_ne!(all()[3], both);
    forget();
    assert_eq!(all(), [0; 4]);
}
