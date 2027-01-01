//! Tests of which rocks broke for all since a word about them was told.
use super::broken_since::Broken;

/// yardbox-0595w16-on: told before 4,871, broken in 4,873. A rock that broke before the word was told is another one by now: a
/// name comes again.
#[test]
fn a_rock_that_broke_since_is_known() {
    let own = Broken::<4>::new();
    assert!(!own.has_since(7, 0));
    own.add(7, 4873);
    assert_eq!([4869, 4873, 4874].map(|told| own.has_since(7, told)), [true, true, false]);
    assert!(!own.has_since(8, 4869) && !own.has_since(0, 0));
}

/// The newest takes the place of the oldest.
#[test]
fn the_oldest_goes() {
    let own = Broken::<2>::new();
    (1..=3).for_each(|name| own.add(name, 10));
    assert_eq!([1, 2, 3].map(|name| own.has_since(name, 10)), [false, true, true]);
}
