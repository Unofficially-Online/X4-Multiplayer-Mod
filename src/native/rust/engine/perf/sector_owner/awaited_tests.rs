//! Tests of the players who wait for a sector that has an owner.
use super::awaited::{ATS, At, LOOKS, MS, PEOPLE, bit, count_step, steps_at};
use super::turns::{hurried, may_read, steps_in_a_row};

/// Each player has a bit of their own, and those of a test have one no player has.
#[test]
fn everybody_who_waits_has_a_bit() {
    let bits = [0, 1, 2, 8].map(bit);
    assert_eq!(bits, [1 << 31, 1, 2, 1 << 7]);
}

/// THE WAIT (s73-busy, s74-busy: 46 s): the reading of the largest sector there, 19,000 objects at 160 in a millisecond, took
/// 48 steps, three times over. It takes some steps now, and so do its people and the look at it.
#[test]
fn a_sector_somebody_waits_for_takes_some_steps() {
    let steps = |[budget, _]: [u64; 2]| 19_000_u64.div_ceil(budget * 160 / 1_000);
    assert_eq!(steps(may_read(0)), 48);
    assert!(steps(hurried(MS, may_read(5))) <= 6);
    assert!(560_usize.div_ceil(PEOPLE) <= 6 && 19_000_u32.div_ceil(LOOKS) <= 10);
}

/// THE QUESTION (t79b-jump-own: 151 steps, and no row said with what): each step is counted once, under what the sector was
/// at, and apart once its people's scripts have ended.
#[test]
fn a_step_of_a_wait_says_what_it_went_by_with() {
    let before = steps_at();
    let steps =
        [(At::Goes, false), (At::Reads, false), (At::Reads, false), (At::Reads, true), (At::Over, true)];
    steps.iter().for_each(|&(at, have_ended)| count_step(at, have_ended));
    let more: [[u64; ATS]; 2] =
        core::array::from_fn(|half| core::array::from_fn(|at| steps_at()[half][at] - before[half][at]));
    assert_eq!(more, [[1, 0, 2, 0, 0, 0], [0, 0, 1, 0, 0, 1]]);
}

/// A wait goes on from step to step, and begins anew behind a step without one.
#[test]
fn a_wait_is_counted_in_a_row() {
    let run = steps_in_a_row([0; 2], 100);
    let run = steps_in_a_row(run, 101);
    assert_eq!(run, [100, 101]);
    assert_eq!(steps_in_a_row(run, 103), [103; 2]);
}
