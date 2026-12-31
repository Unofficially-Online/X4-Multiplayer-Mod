//! The last things of one kind.
use super::lasts::Lasts;

#[test]
fn the_last_ones_are_named_the_oldest_first() {
    let own = Lasts::<2, 3>::new();
    assert_eq!(own.all().count(), 0);
    for step in 1..=5 {
        own.add([step, step * 16]);
    }
    assert!(own.all().eq([[3, 48], [4, 64], [5, 80]]));
    own.clear();
    assert_eq!(own.all().count(), 0);
}
