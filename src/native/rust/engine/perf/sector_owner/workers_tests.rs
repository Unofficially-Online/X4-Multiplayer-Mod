//! Whose hull is put in place of this PC's own while the people of a station grow. X4's part runs in the game only.
use super::workers::is_otherwise;

#[test]
fn a_dwelling_as_told_keeps_its_hull() {
    assert!(!is_otherwise(&[72_000.0, 72_000.0]));
    assert!(!is_otherwise(&[0.0, 0.0]));
}

#[test]
fn one_hit_or_mended_since_gets_what_was_told() {
    assert!(is_otherwise(&[71_999.5, 72_000.0]));
    assert!(is_otherwise(&[72_000.0, 41_250.0]));
}
