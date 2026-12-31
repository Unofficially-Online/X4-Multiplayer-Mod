//! Who came behind the list of a look.
use super::not_compared::mark;

/// Another ship, or the same one at another opening, makes another sum, and the order of the ships makes none.
#[test]
fn the_sum_says_who_and_when() {
    assert_ne!(mark(0xee528, 2257), mark(0xee529, 2257));
    assert_ne!(mark(0xee528, 2257), mark(0xee528, 2258));
    let [one, two] = [mark(0xee528, 2257), mark(0x27f4e, 3949)];
    assert_eq!(one.wrapping_add(two), two.wrapping_add(one));
}
