//! A menu that was told.
use super::menus_told::{CODE, go};
use super::values::Reader;
use super::{questions, talks};

/// News without a whole menu open none, and its first word is no other's.
#[test]
fn half_a_menu_is_none() {
    for bytes in [&[][..], &[1, 0, 0, 0][..], &[1, 0, 0, 0, 9, 0, 0, 0, b'M'][..]] {
        assert!(go(Reader(bytes)).is_none(), "{bytes:?}");
    }
    assert!([talks::CODE, questions::CODE, questions::CODE_END].iter().all(|&other| other != CODE));
}
