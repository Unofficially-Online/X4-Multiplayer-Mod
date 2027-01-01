//! Tests of when a pair of things that pass through each other ends.
use super::passes::is_over;
use super::passes_end::is_due;

/// THE FAULT: X4 keeps a pair whose thing is no more, and the next thing with its number comes into it. It is over as soon as
/// either number is nobody's, and not before.
#[test]
fn a_pair_is_over_with_either_of_its_things() {
    let has = |number: u32| [10, 20, 30].contains(&number);
    assert!(!is_over([10, 20], has) && !is_over([30, 10], has));
    assert!(is_over([10, 21], has) && is_over([11, 20], has) && is_over([11, 21], has));
}

/// A freed number that all PCs share waits four rounds of 600 steps. Each PC looks at least once in any 256 steps before.
#[test]
fn every_pc_looks_before_a_number_is_given_out_again() {
    for freed in [0, 1, 36, 37, 38, 292, 293, 294, 5_000] {
        let looks = (freed + 1..=freed + 256).filter(|&tick| is_due(tick)).count();
        assert_eq!(looks, 1, "freed in {freed}");
    }
}
