//! Tests of what is kept of a ship's engines.
use super::thrust::in_any_order;

/// Each PC may have a ship's engines in another order, but one that does something else is a difference, and so is one more.
#[test]
fn the_order_of_the_engines_says_nothing() {
    let of = |all: &[u64]| in_any_order(all.iter().copied());
    assert_eq!(of(&[5, 6, 7]), of(&[7, 5, 6]));
    assert_ne!(of(&[5, 6, 7]), of(&[5, 6, 8]));
    assert_ne!(of(&[5, 6]), of(&[5, 6, 6]));
    assert_ne!(of(&[5, 5]), of(&[6, 6]), "two alike are not nothing");
}
