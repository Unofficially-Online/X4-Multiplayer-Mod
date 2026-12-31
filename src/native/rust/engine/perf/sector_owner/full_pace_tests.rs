//! Tests of the pace of a sector a player comes into.
use super::Decides;
use super::full_pace::{has_player, is_alike};

/// Everybody's sector has that ship on all PCs in the same step, and how fast one's own goes is no other PC's business. One that
/// flies on every PC, and one that another PC works out, go by the told place.
#[test]
fn only_where_all_who_work_it_out_have_the_ship() {
    assert!(is_alike(Decides::Everyone, false));
    assert!(is_alike(Decides::Here, false));
    assert!(!is_alike(Decides::Here, true));
    assert!(!is_alike(Decides::Elsewhere, true));
    assert!(!is_alike(Decides::Elsewhere, false));
}

/// A sector without a name, and one nobody is in, goes by the told place.
#[test]
fn a_sector_without_a_name_has_no_player() {
    assert!(!has_player(0, 0));
    assert!(!has_player(0, 7));
    assert!(!has_player(5, 0));
}
