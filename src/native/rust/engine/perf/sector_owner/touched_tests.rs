//! Tests of whose work a touch is.
use super::{local, touched};

/// What a script hears at once and which shared numbers are taken counts while a touch of an owned sector is delivered, also
/// behind another touch inside it, and neither before nor after.
#[test]
fn only_what_comes_of_a_touch_counts() {
    let both = || {
        touched::heard();
        touched::takes_shared();
    };
    let before = touched::counted();
    let more = || touched::counted().into_iter().zip(before).map(|(now, before)| now - before);
    both();
    assert!(more().eq([0, 0]), "no touch");
    touched::at(5, false, || {
        both();
        touched::at(6, false, both);
        touched::heard();
    });
    assert!(more().eq([3, 2]));
    both();
    assert!(more().eq([3, 2]), "it is over");
}

/// THE FAULT: nothing said whose a touch is. X4 is at the thing it is about while it is delivered, and behind that at what it was at
/// before; with the switch off at nothing, as it was.
#[test]
fn a_touch_is_of_the_thing_it_is_about() {
    let before = local::event(0);
    let source = |is_work| {
        let mut own = None;
        touched::at(9, is_work, || own = Some(local::source()));
        own
    };
    assert_eq!((source(true), local::source()), (Some(9), 0));
    assert_eq!(source(false), Some(0));
    local::event(before);
}
