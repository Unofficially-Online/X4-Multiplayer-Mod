//! Whose walk ends just now.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::seats::{begins, is_ending};

/// Somebody's walk ends as long as its place in the list is its own, and nobody else's does by that.
#[test]
fn a_walk_ends_for_its_own_walker_alone() {
    let list = [const { AtomicUsize::new(0) }; 2];
    assert!(!is_ending(&list, 0) && !is_ending(&list, 7));
    let first = begins(&list, 7).expect("there is room");
    let second = begins(&list, 9).expect("on another thread");
    assert!([7, 9].iter().all(|&who| is_ending(&list, who)));
    assert!(![0, 8].iter().any(|&who| is_ending(&list, who)));
    assert!(begins(&list, 11).is_none() && !is_ending(&list, 11));
    first.store(0, Relaxed);
    assert!(!is_ending(&list, 7) && is_ending(&list, 9));
    assert!(begins(&list, 11).is_some_and(|own| core::ptr::eq(own, first)));
    second.store(0, Relaxed);
    assert!(is_ending(&list, 11) && !is_ending(&list, 9));
}
