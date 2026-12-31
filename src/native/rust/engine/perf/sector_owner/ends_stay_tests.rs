//! What a record ends is not picked up alive.
use super::ends_stay::stays;

#[test]
fn an_end_told_for_now_stays() {
    // THE FAULT: the owner's ship took the piece in between the record and the next step, and it lived on there alone.
    assert!(stays(true, Some(100.0), 100.0), "in the record's step");
    assert!(stays(true, Some(100.0), 100.1), "and in the next one, ahead of its end");
    assert!(stays(true, None, 100.0), "X4 has it in its queue, but not yet with the thing");
}

#[test]
fn all_others_are_called_off() {
    assert!(!stays(false, Some(100.0), 100.0), "no record told it");
    assert!(!stays(false, None, 100.0), "there is none");
    assert!(!stays(true, Some(400.0), 100.0), "it is a wreck by now, with an end of its own");
}
