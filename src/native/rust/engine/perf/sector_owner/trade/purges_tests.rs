//! Who takes a deal away whose goods have come, without X4.
use super::purges::{After, PATIENCE, Purge, after, purge};
use crate::perf::sector_owner::Decides;

/// Where every PC works the ship out, or nobody is a ship, X4 does as ever.
#[test]
fn without_an_owner_it_is_x4s() {
    for lies in [None, Some(Decides::Everyone)] {
        for (has_name, has_order) in [(false, false), (false, true), (true, false), (true, true)] {
            assert_eq!(purge(lies, has_name, has_order), Purge::X4s, "{lies:?} {has_name} {has_order}");
        }
    }
}

/// The copy of another PC's ship has lost its order: the deal waits for that PC's word, and that PC tells it when its own ship
/// has none either.
#[test]
fn without_an_order_its_owner_ends_it() {
    assert_eq!(purge(Some(Decides::Elsewhere), true, false), Purge::Waits);
    assert_eq!(purge(Some(Decides::Here), true, false), Purge::Told);
}

/// An order keeps the deal in X4, too, and one that only this PC knows nobody else can end.
#[test]
fn with_an_order_or_without_a_name_it_is_x4s() {
    for lies in [Decides::Elsewhere, Decides::Here] {
        assert_eq!(purge(Some(lies), true, true), Purge::X4s);
        assert_eq!(purge(Some(lies), false, false), Purge::X4s);
    }
}

/// While its owner is there the deal waits, however long; an order here does not end it before the owner's word.
#[test]
fn it_waits_for_its_owner() {
    for waited in [0, PATIENCE, u64::MAX] {
        for has_order in [false, true] {
            assert_eq!(after(Some(Decides::Elsewhere), has_order, waited), After::Waits);
        }
    }
}

/// Its owner has left, or the sector has changed hands: a word on its way is waited for. Then the new owner tells the end, and
/// where every PC works the ship out, or it is gone, each does what X4's event would have done.
#[test]
fn nobody_waits_for_ever() {
    for (lies, then) in
        [(Some(Decides::Here), After::Told), (Some(Decides::Everyone), After::Purged), (None, After::Purged)]
    {
        assert_eq!(after(lies, false, PATIENCE - 1), After::Waits, "{lies:?}");
        assert_eq!(after(lies, false, PATIENCE), then, "{lies:?}");
        assert_eq!(after(lies, true, 0), After::Ordered, "{lies:?}");
    }
}
