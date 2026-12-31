//! What C says of the ships whose people's scripts ended.
use super::ends::of;

/// Two numbers in one: engines, and weapons and ships. Below 0 is neither.
#[test]
fn both_numbers_come_back() {
    assert_eq!(of(0), Some([0, 0]));
    assert_eq!(of(2), Some([2, 0]));
    assert_eq!(of(3 | 5 << 32), Some([3, 5]));
    assert_eq!(of(-1), None);
}
