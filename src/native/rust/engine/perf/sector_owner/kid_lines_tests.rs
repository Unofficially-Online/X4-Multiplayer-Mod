//! How many lines the children of an object need.
use super::kid_lines::{IN_LINE, NAMED, behind};

/// A line has `IN_LINE` children, and an object that does not fit is left out whole.
#[test]
fn an_object_has_all_its_lines_or_none() {
    assert_eq!(behind([0, 0], 2), Some([1, 2]));
    assert_eq!(behind([1, 2], IN_LINE), Some([2, 2 + IN_LINE as u64]));
    assert_eq!(behind([2, 66], IN_LINE + 1), Some([4, 67 + IN_LINE as u64]));
    assert_eq!(behind([0, 0], NAMED as usize + 1), None, "more children than wait for the log");
    assert_eq!(behind([1 << 11, 0], 2), None, "more lines than wait for the log");
    assert_eq!(behind([(1 << 11) - 1, 0], 2), Some([1 << 11, 2]));
}
