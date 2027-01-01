//! How often a PC says that it holds somebody up, and how long others rest for a sector.
use super::waits_first::{RESTS, is_due, may_rest};

/// It is said at once, and again only when the record is done and it still holds somebody up.
#[test]
fn who_holds_somebody_up_says_so_at_once_and_seldom_again() {
    assert!(is_due(0, 17_372));
    assert!(!is_due(17_372, 17_373) && !is_due(17_372, 17_491) && is_due(17_372, 17_492));
}

/// THE FAULT (row 624): all other turns rested for 4,700 steps. An owner works 280 to 651 steps for one as a rule.
#[test]
fn others_rest_for_some_steps_only() {
    assert!(may_rest([17_347, 17_347]) && may_rest([17_347, 17_346 + RESTS]));
    assert!(!may_rest([17_347, 17_347 + RESTS]) && !may_rest([17_347, 22_043]));
}
