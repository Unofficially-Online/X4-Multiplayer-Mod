//! Tests of what becomes of the crystals on rocks.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use super::crystals::{
    AGAIN, AS_ROLLED, CHANGED, Deed, GONE, IN_ONE, Kept, RENEWED, STAYS, Together, USED_UP, WORDS, deed,
    is_near, runs, takes_in,
};
use super::passing;
use super::records::{CRYSTAL, DOORS};

/// The word has one door, and it keeps its place in the line: a rock's last word is the one that was told last.
#[test]
fn the_word_has_a_door() {
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&CRYSTAL)).count(), 1);
    assert_eq!(passing::names_at(CRYSTAL), None);
}

/// THE FAULT: a crystal mined in an owned sector was there again for a PC that made its rock later. What is said last of a rock
/// stands, however long it is until somebody makes the rock, until the rock lies in its field again.
#[test]
fn a_mined_crystal_stays_mined() {
    let kept = Kept::<4>::new();
    assert_eq!(kept.of(7), None);
    kept.notes(7, 0x9ec, GONE);
    kept.notes(8, 0x9ec, CHANGED);
    assert_eq!([kept.of(7), kept.of(8), kept.of(0)], [Some((0x9ec, GONE)), Some((0x9ec, CHANGED)), None]);
    assert_eq!(deed(GONE, Some(false)), Deed::Ends);
    kept.notes(8, 0x9ec, GONE);
    kept.notes(7, 0x9ec, AS_ROLLED);
    assert_eq!([kept.of(7), kept.of(8)], [None, Some((0x9ec, GONE))]);
}

/// What is to be done with each crystal, here where the rock has a rare one, a common one, or none: nothing is ended or hung
/// where it is as it should be, so whoever told it, and did it already, does nothing more.
#[test]
fn only_what_is_otherwise_changes() {
    let of = |said| [Some(true), Some(false), None].map(|has| deed(said, has));
    use Deed::{Changes, Ends, Nothing};
    assert_eq!(of(GONE), [Ends, Ends, Nothing]);
    assert_eq!(of(CHANGED), [Changes, Nothing, Nothing]);
    assert_eq!([of(STAYS), of(AS_ROLLED)], [[Nothing; 3]; 2]);
}

/// A sector's time is said like a rock's word, and no rock's word can be taken for one.
#[test]
fn a_sectors_time_runs_until_it_is_over() {
    let kept = Kept::<4>::new();
    kept.notes(0x9ec, 0x9ec, 1_260.5f64.to_bits());
    let until = kept.of(0x9ec).unwrap().1;
    assert_eq!([1_200.0, 1_260.5, 1_260.6].map(|now| runs(until, now)), [true, true, false]);
    assert!([AS_ROLLED, GONE, CHANGED, STAYS].into_iter().all(|said| !runs(said, 0.05)));
}

/// Three kilometres from one of the players there; with nobody there all are far.
#[test]
fn a_rare_one_near_a_player_stays() {
    let players = [[0.0, 0.0, 0.0], [10_000.0, 0.0, 0.0]];
    let near = |x: f32| is_near([x, 0.0, 0.0], players);
    assert_eq!([3_000.0, 3_001.0, 6_999.0, 7_000.0, 12_000.0].map(near), [true, false, false, true, true]);
    assert!(!is_near([0.0; 3], []));
}

/// A rock that this PC had and has no longer is told once; one it never had, for its player is not there yet, is not.
#[test]
fn a_rock_that_left_is_as_rolled() {
    let kept = Kept::<4>::new();
    kept.notes(0x9ec, 0x9ec, 1_260.5f64.to_bits());
    kept.notes(7, 0x9ec, GONE);
    kept.notes(8, 0x9ec, GONE);
    let left = |here: &[u64]| {
        let mut all = Vec::new();
        kept.left(|name| here.contains(&name), |name, sector| all.push((name, sector)));
        all
    };
    assert_eq!([left(&[7]), left(&[7])], [Vec::new(), Vec::new()]);
    assert_eq!(left(&[]), [(7, 0x9ec)]);
    assert_eq!(left(&[]), []);
    assert_eq!(left(&[8]), []);
    // Another rock in the same place was not seen yet.
    kept.notes(8, 0x9ec, AS_ROLLED);
    kept.notes(9, 0x9ec, GONE);
    assert_eq!(left(&[]), []);
}

/// THE FAULT: the first PC that let go of a rock had its mined crystal back on all, before the eyes of the player who mined it. The
/// PC that has the rock still says the word again, and is the one that says when it is over: also when the rock left it while its
/// own word was on the way.
#[test]
fn the_last_one_that_has_the_rock_says_when_it_is_over() {
    let [has_it, lost_it] = [(); 2].map(|()| Kept::<4>::new());
    let left = |kept: &Kept<4>, is_here: bool| {
        let mut many = 0;
        kept.left(|_| is_here, |_, _| many += 1);
        many
    };
    for own in [&has_it, &lost_it] {
        own.notes(7, 0x9ec, GONE);
    }
    assert_eq!([left(&has_it, true), left(&lost_it, true), left(&lost_it, false)], [0, 0, 1]);
    for own in [&has_it, &lost_it] {
        own.notes(7, 0x9ec, AS_ROLLED);
        own.notes(7, 0x9ec, GONE);
    }
    has_it.saw(7);
    assert_eq!([left(&lost_it, false), left(&has_it, false), left(&has_it, false)], [0, 1, 0]);
}

/// THE FAULT: one PC lets go of a rock, a second one mines its crystal in the same turn, and what a third says once more comes last
/// of all: the rock had its crystal back. What is said once more counts only when nobody said anything since. A sector's time may
/// have the same bit and is no word said again.
#[test]
fn what_is_said_once_more_covers_nothing_newer() {
    let kept = Kept::<4>::new();
    let says = |name: u64, told: u64| takes_in(&kept, name, 0x9ec, told);
    assert_eq!(says(7, STAYS), Some((AS_ROLLED, STAYS, false)));
    assert_eq!(says(7, AS_ROLLED), Some((STAYS, AS_ROLLED, false)));
    assert_eq!([says(7, GONE), says(7, STAYS | AGAIN)], [Some((AS_ROLLED, GONE, false)), None]);
    assert_eq!(kept.of(7), Some((0x9ec, GONE)));
    assert_eq!(says(7, AS_ROLLED), Some((GONE, AS_ROLLED, false)));
    assert_eq!([says(7, GONE | AGAIN), says(7, GONE | AGAIN)], [Some((AS_ROLLED, GONE, false)), None]);
    let until = 1_260.5f64.to_bits() | AGAIN;
    assert_eq!(says(0x9ec, until), Some((AS_ROLLED, until, false)));
    assert_eq!(says(0x9ec, until + 1), Some((until, until + 1, false)));
}

/// THE FAULT (row 455, pieces-0591): a heavy gun broke a whole rock, and it came back with its crystal out of the field of a friend
/// who came later. It is used up until that is taken off, whatever is said of its crystal, by a PC that let go of the rock or by one
/// that says a word again; and no PC says it has left.
#[test]
fn a_rock_that_is_used_up_stays_so() {
    let kept = Kept::<4>::new();
    let says = |name: u64, told: u64| takes_in(&kept, name, 0x9ec, told);
    assert_eq!(says(7, RENEWED), None);
    assert_eq!(says(7, GONE), Some((AS_ROLLED, GONE, false)));
    kept.saw(7);
    assert_eq!(says(7, USED_UP), Some((GONE, USED_UP, false)));
    for told in [USED_UP, AS_ROLLED, GONE, CHANGED, STAYS, GONE | AGAIN] {
        assert_eq!(says(7, told), None);
    }
    kept.left(|_| false, |_, _| panic!("it is not said to have left"));
    says(8, GONE);
    says(0x9ec, 1_260.5f64.to_bits());
    assert_eq!(kept.used_up().collect::<Vec<_>>(), [(7, 0x9ec)]);
    assert_eq!([Some(true), Some(false), None].map(|has| deed(USED_UP, has)), [Deed::Nothing; 3]);
    assert_eq!(says(7, RENEWED), Some((USED_UP, AS_ROLLED, false)));
    assert_eq!([says(7, RENEWED), says(7, USED_UP)], [None, Some((AS_ROLLED, USED_UP, false))]);
    assert_eq!(says(0x9ec, RENEWED), Some((1_260.5f64.to_bits(), RENEWED, false)));
}

/// THE FAULT: a friend flies off after long mining together, and hundreds of rocks leave in one look: a record each. As many as fit
/// go into one, none is left out, and none is said with another sector's.
#[test]
fn many_rocks_go_into_few_records() {
    let mut told = Vec::new();
    let mut tell = |sector: u64, said: u64, names: &[u64]| told.push((sector, said, names.to_vec()));
    let mut together = Together::default();
    (1..=2 * IN_ONE as u64 + 1).for_each(|name| together.add([name, 0x9ec, AS_ROLLED], &mut tell));
    together.add([90, 0x9ed, AS_ROLLED], &mut tell);
    together.add([91, 0x9ed, GONE | AGAIN], &mut tell);
    (0..2).for_each(|_| together.go(&mut tell));
    assert_eq!(told.iter().map(|(_, _, names)| names.len()).collect::<Vec<_>>(), [IN_ONE, IN_ONE, 1, 1, 1]);
    assert!(told.iter().take(3).flat_map(|(_, _, names)| names).copied().eq(1..=2 * IN_ONE as u64 + 1));
    assert_eq!(told[3..], [(0x9ed, AS_ROLLED, [90].to_vec()), (0x9ed, GONE | AGAIN, [91].to_vec())]);
}

/// Without room one word makes room for the next, a free place is taken before, and two PCs that heard the same words in the same
/// order have the same ones.
#[test]
fn all_forget_the_same_one() {
    let [one, other] = [(); 2].map(|()| Box::new(Kept::<4>::new()));
    let full: Vec<_> = [&one, &other]
        .map(|kept| {
            let mut full: Vec<_> = (1..=4).map(|name| kept.notes(name, 9, GONE)).collect();
            kept.notes(2, 9, AS_ROLLED);
            full.extend([5, 6].map(|name| kept.notes(name, 9, CHANGED)));
            full
        })
        .into_iter()
        .collect();
    assert_eq!(full[0], [false, false, false, false, false, true]);
    assert_eq!(full[0], full[1]);
    assert_eq!(one.of(6), Some((9, CHANGED)));
    assert_eq!((1..=6).filter(|&name| one.of(name).is_some()).count(), 4);
    assert!((1..=6).all(|name| one.of(name) == other.of(name)));
}

/// Whoever joins has the same words in the same places, so that the same one makes room next.
#[test]
fn whoever_joins_has_them_all() {
    let kept = Kept::<4>::new();
    (1..=3).for_each(|name| _ = kept.notes(name, 9, GONE));
    kept.notes(2, 9, AS_ROLLED);
    assert_eq!(kept.words(), 3 * WORDS);
    let joined = Kept::<4>::new();
    for at in 0..kept.words() {
        joined.takes(at, kept.word(at).unwrap()).unwrap();
    }
    assert!(kept.word(kept.words()).is_none() && joined.takes(4 * WORDS, 1).is_none());
    for own in [&kept, &joined] {
        (4..=6).for_each(|name| _ = own.notes(name, 9, CHANGED));
    }
    assert!((1..=6).all(|name| kept.of(name) == joined.of(name)));
    kept.clear();
    assert!(kept.words() == 0 && kept.of(1).is_none());
}
