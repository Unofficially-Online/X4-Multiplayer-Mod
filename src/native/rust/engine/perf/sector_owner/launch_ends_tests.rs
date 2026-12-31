//! When a launch is over, by how a ship flies.
use super::launch_ends::{Moves, comes, end_of, sum_of};

/// THE FAULT: one tower came out of its bay in another step on each PC, and its launch was over in another one. Since when it flies
/// is told, so it is over at one time.
#[test]
fn a_launch_is_over_so_long_after_the_flight_began() {
    assert_eq!(end_of(Moves::Slows(612.5, 0.0), true), Some(622.5));
    assert_eq!(end_of(Moves::SpeedsUp(612.5), true), Some(617.5));
    assert_eq!(end_of(Moves::SpeedsUp(612.5), false), Some(617.5));
}

/// A tower that was put next to a wall slows down for some time, and X4 has no event for it. A ship that is no tower gets none
/// where it slows down, and nothing that flies otherwise is being launched.
#[test]
fn nothing_else_is_a_launch() {
    assert_eq!(end_of(Moves::Slows(612.5, 3.0), true), None);
    assert_eq!(end_of(Moves::Slows(612.5, 0.0), false), None);
    assert_eq!([true, false].map(|own| end_of(Moves::Else, own)), [None; 2]);
}

/// What should be over by now is over in the next step, on every PC.
#[test]
fn what_is_late_comes_in_the_next_step() {
    assert_eq!(comes(622.5, 615.0), 622.5);
    let late = [comes(600.0, 615.0), comes(615.0, 615.0)];
    assert!(late[0] == late[1] && late[0] > 615.0 && late[0] <= 615.05);
}

/// The PCs may list the ships of a sector in another order.
#[test]
fn the_number_says_which_and_when() {
    let [one, other] = [sum_of(7, 622.5), sum_of(9, 622.5)];
    assert_eq!(one.wrapping_add(other), other.wrapping_add(one));
    assert!(one != other && one != sum_of(7, 622.55));
}
