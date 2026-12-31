//! Tests of what a state with players' solvers counts for.
use super::solvers::counts;

/// A ship that crosses is counted on every PC the same, whatever was here; a turn is counted apart, for its owner has none.
#[test]
fn a_turn_is_counted_apart() {
    let [here, there] = [counts(true, 1, 0, 0), counts(true, 0, 1, 0)];
    assert_eq!((here[0], here[1], there[0], there[1]), (1, 1, 1, 0));
    assert_eq!(counts(true, 0, 0, 1), [0, 0, 1, 0, 0]);
    assert_eq!(counts(false, 2, 1, 1), [0, 0, 0, 3, 1]);
}
