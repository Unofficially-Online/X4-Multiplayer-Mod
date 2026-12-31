//! What is counted of delays.
use super::delays::Delays;

/// Up to a second is no delay to name, one step more is; the longest names whose it was, and the first of two as long stays.
#[test]
fn the_longest_says_whose_it_was() {
    let own = Delays::new(0u32);
    assert_eq!(own.all(), ([0; 4], 0));
    for (steps, who) in [(7, 1), (20, 2), (21, 3), (0, 4), (21, 5)] {
        own.add(steps, || who);
    }
    assert_eq!(own.all(), ([5, 2, 69, 21], 3));
    own.add(2361, || 6);
    assert_eq!(own.all(), ([6, 3, 2430, 2361], 6));
}
