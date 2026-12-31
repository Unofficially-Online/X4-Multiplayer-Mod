//! Tests of the places that are asked for behind a put.
use super::just_put::{Puts, are_apart, sum_of};

/// In the four steps behind its put, and in no other, a ship is answered for, with all that hangs on it.
#[test]
fn a_ship_that_was_put_and_its_guns_are_known_for_four_steps() {
    let puts = Puts::<4>::new();
    assert!(!puts.has([7].into_iter(), 0), "nothing was put");
    assert!(puts.add(7, 100));
    let gun = || [31, 30, 7, 2].into_iter();
    assert_eq!([99, 100, 101, 104, 105].map(|tick| puts.has(gun(), tick)), [false, true, true, true, false]);
    assert!(!puts.has([31, 30, 8, 2].into_iter(), 101), "another ship");
    assert!(!puts.has(core::iter::empty(), 101));
}

/// A sector handed over answers for the ships in it, and each put has its own steps.
#[test]
fn each_put_has_its_own_steps() {
    let puts = Puts::<4>::new();
    assert!(puts.add(2, 100) && puts.add(7, 103));
    let at = |own: u64, tick| puts.has([own].into_iter(), tick);
    assert_eq!(
        [at(2, 104), at(7, 104), at(2, 105), at(7, 107), at(7, 108)],
        [true, true, false, true, false]
    );
}

/// What is over makes room, the same thing put again has one place, and a list that is full says so.
#[test]
fn old_puts_make_room() {
    let puts = Puts::<2>::new();
    assert!(puts.add(1, 10) && puts.add(1, 11) && puts.add(2, 12));
    assert!(!puts.add(3, 13), "both places are taken");
    assert!(puts.has([1].into_iter(), 15) && puts.has([2].into_iter(), 16) && !puts.has([3].into_iter(), 13));
    assert!(puts.add(4, 17) && puts.add(5, 17));
    assert!(puts.has([4].into_iter(), 17) && puts.has([5].into_iter(), 17) && !puts.has([2].into_iter(), 17));
}

/// Apart from a centimetre on, and whenever one of the two is no place at all.
#[test]
fn apart_from_a_centimetre_on() {
    let own = [100.0, -20.0, 3.0];
    assert!(!are_apart(own, own) && !are_apart(own, [100.005, -20.0, 3.0]));
    assert!(are_apart(own, [100.02, -20.0, 3.0]) && are_apart(own, [100.0, -20.0, 17.0]));
    assert!(are_apart(own, [f32::NAN, -20.0, 3.0]));
}

/// The sum tells guns, steps and places apart, to the last bit.
#[test]
fn a_shot_has_its_own_number() {
    let pose: [f32; 16] = core::array::from_fn(|i| i as f32);
    let mut moved = pose;
    moved[0] = f32::from_bits(moved[1].to_bits() + 1);
    let own = sum_of(5, 90, &pose);
    assert_eq!(own, sum_of(5, 90, &pose));
    assert!(
        [sum_of(6, 90, &pose), sum_of(5, 91, &pose), sum_of(5, 90, &moved)].iter().all(|&other| other != own)
    );
}
