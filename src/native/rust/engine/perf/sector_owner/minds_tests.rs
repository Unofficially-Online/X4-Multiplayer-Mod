//! What `minds` takes for a change.
use super::minds::{bits, is_another};

/// One that is no longer there is another one, and so is one that has run down; one that X4 set to what it was is not.
#[test]
fn a_change_is_seen() {
    let own = Some((-0.5, 0.01, 300.0));
    assert!(!is_another(own, own) && !is_another(None, None));
    assert!(is_another(own, None) && is_another(None, own));
    assert!(is_another(own, Some((-0.5, 0.01, 299.9))) && is_another(own, Some((-0.49, 0.01, 300.0))));
}

/// What there is not has no bits, and what there is has some.
#[test]
fn none_is_nothing() {
    assert_eq!(bits(None), [0; 3]);
    assert_eq!(bits(Some((1.0, 0.0, 2.0))), [0x3f80_0000, 0, 0x4000_0000_0000_0000]);
}
