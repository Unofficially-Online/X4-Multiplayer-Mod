//! Tests of the counters for ships that nobody steers.
use core::ptr;
use core::sync::atomic::Ordering::Relaxed;

use super::glides::counter;

/// Each of the fourteen things C can say has a counter of its own, and nothing else has one.
#[test]
fn each_thing_has_its_counter() {
    let all = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13].map(|what| counter(what).expect("it has one"));
    for (at, own) in all.into_iter().enumerate() {
        assert!(all[..at].iter().all(|&other| !ptr::eq(own, other)));
    }
    assert!(counter(14).is_none() && counter(-1).is_none());
}

/// Without a sector to read, and without C's functions, nothing is called off.
#[test]
fn nothing_is_called_off_of_nothing() {
    super::glides::call_off(0);
    for what in 4..8 {
        assert_eq!(counter(what).map(|own| own.load(Relaxed)), Some(0));
    }
}
