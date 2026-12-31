//! Tests of how long who died is held.
use super::remains::Added::{Anew, Full, New};
use super::remains::{HELD, Held};

/// Those that `held` lets go in step `tick`, the first four.
fn gone<const N: usize>(held: &Held<N>, tick: u64, are_all: bool) -> [u64; 4] {
    let (mut all, mut count) = ([0; 4], 0);
    held.end(tick, are_all, |own| {
        all[count] = own;
        count += 1;
    });
    all
}

/// THE FAULT: a ship shot beside a player was there for 28 steps on that player's PC and for one on the other, and the scripts heard
/// of the kill in between. Now it goes on every PC in the same step, long behind that.
#[test]
fn all_go_in_the_step_their_time_is_up() {
    let held = Held::<4>::new();
    assert_eq!([held.add(0x71, 6_913, true), held.add(0x72, 6_914, true)], [New; 2]);
    assert_eq!(gone(&held, 6_931, false), [0; 4]);
    assert_eq!(gone(&held, 6_912 + HELD, false), [0; 4]);
    assert_eq!(gone(&held, 6_913 + HELD, false), [0x71, 0, 0, 0]);
    assert_eq!(gone(&held, 6_914 + HELD, false), [0x72, 0, 0, 0]);
    assert_eq!(gone(&held, 6_915 + HELD, false), [0; 4]);
}

/// Somebody joins, or the session ends: nobody is held any longer.
#[test]
fn all_go_before_a_save() {
    let held = Held::<4>::new();
    assert_eq!([held.add(0x71, 100, true), held.add(0x72, 200, false)], [New; 2]);
    assert_eq!(gone(&held, 201, true), [0x71, 0x72, 0, 0]);
    assert_eq!(gone(&held, 201, true), [0; 4]);
    assert_eq!(held.count(), 0);
}

/// A wreck that is shot to pieces dies a second time: it is held once, and its time begins anew. A place that is free is used again.
#[test]
fn a_second_death_begins_anew() {
    let held = Held::<2>::new();
    let add = |runtime, tick| held.add(runtime, tick, true);
    assert_eq!([add(0x71, 100), add(0x71, 900), add(0x72, 901)], [New, Anew, New]);
    assert_eq!(add(0x73, 902), Full);
    assert_eq!(gone(&held, 100 + HELD, false), [0; 4]);
    assert_eq!(gone(&held, 900 + HELD, false), [0x71, 0, 0, 0]);
    assert_eq!(add(0x73, 901 + HELD), New);
}

/// THE FAULT: PC 1 alone had 313 dead crates among its 512, and 183 that both PCs had found no place there, but did on PC 2. What a
/// PC has for itself takes no place of the others, and those are too many in the same step on every PC.
#[test]
fn what_one_pc_has_alone_takes_no_place_of_the_others() {
    let (first, second) = (Held::<8>::new(), Held::<8>::new());
    let alone = [0x11, 0x12, 0x13].map(|own| first.add(own, 100, false));
    assert_eq!(alone, [New, New, Full]);
    for held in [&first, &second] {
        let shared = [0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77].map(|own| held.add(own, 101, true));
        assert_eq!(shared, [New, New, New, New, New, New, Full]);
    }
    assert_eq!([first.count(), second.count()], [8, 6]);
}

/// One a PC held for itself is told as everybody's: from then on it stands with those, and leaves its place to another.
#[test]
fn one_told_as_everybodys_changes_its_part() {
    let held = Held::<4>::new();
    assert_eq!([held.add(0x11, 100, false), held.add(0x12, 101, false)], [New, Full]);
    assert_eq!([held.add(0x11, 102, true), held.add(0x12, 103, false)], [Anew, New]);
    assert_eq!([held.add(0x11, 104, false), held.add(0x13, 104, false)], [Anew, Full]);
    assert_eq!(gone(&held, 103 + HELD, false), [0x12, 0, 0, 0]);
    assert_eq!(gone(&held, 104 + HELD, false), [0x11, 0, 0, 0]);
    assert_eq!(held.count(), 0);
}
