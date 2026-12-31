//! Tests of the times in the lines about ships that leave their docks.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::undock_times::{NOW, from_now, of_words};

/// The step the frigate of loop3-0562-newborn was let go in, 6,666, as a time of the game.
const LET_GO: f64 = 7_333.3;

/// A time is told as milliseconds from now: 60 less is 0.06 s before. What is far from now, or no time at all, is not told.
#[test]
fn a_time_is_told_from_now_on() {
    assert_eq!(from_now(LET_GO, LET_GO), Some(NOW));
    assert_eq!(from_now(LET_GO - 0.06, LET_GO), Some(NOW - 60));
    assert_eq!(from_now(LET_GO + 30.0, LET_GO), Some(NOW + 30_000));
    assert_eq!(from_now(LET_GO - 30.1, LET_GO), None);
    assert_eq!(from_now(f64::NAN, LET_GO), None);
    assert_eq!(from_now(-1.0, 5.0), None);
    assert_eq!(from_now(0.0, 5.0), None, "an empty word in a game that has just begun");
    assert_eq!(from_now(f64::from_bits(0x1_8000_0001), 5.0), None, "a small number in one");
}

/// Each word that is a time has a line of its own: whose it is, and where.
#[test]
fn each_time_among_the_words_is_named_by_its_place() {
    let words = [1.5f64, LET_GO - 0.05, 0.0, f64::from_bits(0x1_4000_0000), LET_GO + 1.0, -LET_GO];
    let mut all = Vec::new();
    let first = Address::new(words.as_ptr() as usize);
    of_words((4, words.len()), LET_GO, |at| first.offset(at), &mut |name, time| all.push((name, time)));
    assert_eq!(all, [(0x4_0008, NOW - 50), (0x4_0020, NOW + 1_000)]);
}
