//! Tests of what a broken module does for everybody.
use super::idles::Then::{GoesOn, Stops};
use super::idles::then;
use super::worn::{Shares, pack, split, told_of, unpack};

/// A module that breaks stops once, and goes on when it is whole, but for one somebody has stopped.
#[test]
fn a_broken_module_stops_once_and_goes_on_once() {
    assert_eq!(then(true, [false, true]), Some(Stops));
    assert_eq!(then(true, [false, false]), Some(Stops));
    assert_eq!(then(true, [true, true]), None);
    assert_eq!(then(false, [true, true]), Some(GoesOn));
    assert_eq!(then(false, [true, false]), None);
    assert_eq!(then(false, [false, true]), None);
}

/// THE FAULT: a shot broke a module on the owner's PC, and the record told the others its share alone. Now it says that the
/// module is broken as well, also of one that works with no share at all and of one that has none.
#[test]
fn a_record_says_that_a_module_is_broken() {
    let modules =
        [(0x7_efa8, told_of(0.4, true)), (0x7_efa9, told_of(0.0, true)), (0x7_efaa, told_of(1.0, false))];
    let mut room = [0; 64];
    let bytes = pack(&mut room, modules.into_iter()).expect("room");
    let (told, _) = split(&room[..bytes]).expect("three modules");
    let heard = |at: usize| unpack(told).nth(at).expect("it was told").1;
    assert_eq!([0, 1, 2].map(|at| heard(at).is_sign_negative()), [true, true, false]);
    assert_eq!([0, 1, 2].map(|at| heard(at).abs()), [0.4, 0.0, 1.0]);
}

/// What is kept of a module knows whether it is broken; one nothing is told of is whole.
#[test]
fn what_is_kept_says_whether_a_module_is_broken() {
    let all = Shares::<64>::new();
    assert!(!all.of(7, 100).is_sign_negative());
    assert!(all.tell((7, 100, told_of(0.0, true)), |_| false));
    assert!(all.of(7, 100).is_sign_negative());
    assert!(all.tell((7, 100, told_of(0.3, false)), |_| false));
    assert!(!all.of(7, 100).is_sign_negative());
}
