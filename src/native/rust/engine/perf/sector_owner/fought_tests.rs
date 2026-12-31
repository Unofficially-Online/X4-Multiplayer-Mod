//! Tests of what a sector's things keep of a fight when it opens.
use x4::Cell;

use super::fought::{sum_of, time_of, with_halt, with_one_aboard};
use super::struck::NEVER;

/// Whatever each PC has seen of the hand-over, all have the time that was told; and the next hit is told on all of them, for that
/// needs a second since the last one.
#[test]
fn the_last_attack_is_the_one_that_was_told_and_a_second_ago_at_the_latest() {
    assert_eq!(time_of(612.5, 640.0), 612.5);
    assert_eq!(time_of(639.75, 640.0), 639.0);
    assert_eq!(time_of(NEVER, 640.0), NEVER);
    assert_eq!(time_of(NEVER, 0.0), NEVER);
    assert_eq!(time_of(0.25, 0.5), -0.5);
}

/// What keeps a player's ship from travelling makes its number another one; without that it is as it was.
#[test]
fn a_halt_is_in_the_number_of_a_players_ship() {
    let one = (0x1234_5678, 0b1001);
    assert_eq!(with_halt(one, 0), one);
    let [kept, longer] = [7, 9].map(|own| with_halt(one, own));
    assert!(kept.0 != one.0 && kept.0 != longer.0 && kept.0 != 0);
    assert_eq!(kept.1 & 0xf, one.1, "the other parts are as they were");
    assert_eq!(with_halt((0, 0), 7), (0, 0), "nobody could read it");
}

/// Two players in one ship: what keeps it counts once, or the second would take it out of the number again.
#[test]
fn a_ship_with_two_players_counts_once() {
    let runtimes = [3, 5, 8].map(Cell::new);
    assert!(with_one_aboard(&runtimes, &[5, 5, 9, 0]).eq([5]));
    assert!(with_one_aboard(&runtimes, &[0; 8]).eq([]));
}

/// The PCs list the things of a sector in another order.
#[test]
fn the_number_says_which_and_when_in_any_order() {
    let [one, other] = [sum_of(7, 612.5), sum_of(9, 630.0)];
    assert_eq!(one.wrapping_add(other), other.wrapping_add(one));
    assert_ne!(one.wrapping_add(other), sum_of(9, 612.5).wrapping_add(sum_of(7, 630.0)));
    assert_ne!(sum_of(7, 612.5), sum_of(7, 612.75));
}
