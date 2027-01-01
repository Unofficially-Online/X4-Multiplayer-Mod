//! Behind which stops X4 steps its world on without us (`stops_finish`).
use super::stops_finish::{STOP_LOADS, STOP_WINDOW_CLOSED, steps_on};

/// THE FAULT (close2-02993a-w, and the owner's X4 an hour before): X4 steps the world once more behind a closed window, and a ship's
/// script went round in that step for ever. So they rest there as behind every other stop.
#[test]
fn scripts_rest_behind_a_closed_window_too() {
    assert!(steps_on(STOP_WINDOW_CLOSED));
    assert!([1, 5, 7, 62, 96].into_iter().all(steps_on));
    assert!(!steps_on(STOP_LOADS));
}
