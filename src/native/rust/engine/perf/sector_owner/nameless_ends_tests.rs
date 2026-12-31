//! What ends before it has a name (`nameless_ends`).
use super::Decides;
use super::nameless_ends::{End, end, is_kept};

/// Only what a ship laid out or let fall is kept, and only where a sector has an owner.
#[test]
fn a_crate_without_a_name_does_not_end_on_one_pc_alone() {
    assert_eq!(end(Decides::Elsewhere, true), End::Never);
    assert_eq!(end(Decides::Here, true), End::Told);
    assert_eq!(end(Decides::Everyone, true), End::Now);
    for who in [Decides::Elsewhere, Decides::Here, Decides::Everyone] {
        assert_eq!(end(who, false), End::Now, "it may never get a name");
    }
}

/// The owner alone puts it aside; without room X4 ends it, as before.
#[test]
fn the_owner_tells_the_end_later() {
    assert!(is_kept(End::Never, || unreachable!("another PC decides")));
    assert!(!is_kept(End::Now, || unreachable!("X4 does it")));
    assert!(is_kept(End::Told, || true));
    assert!(!is_kept(End::Told, || false));
}
