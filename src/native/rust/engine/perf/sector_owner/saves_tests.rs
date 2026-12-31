//! Tests of the round before an autosave: what a PC tells in it, and what stays the same on every PC.
extern crate std;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::vec::Vec;

use super::events::uncounted;
use super::pilot::Work;
use super::saves::{Round, begins, has_key, is_near, is_too_long, may_say, names_none, sum, write_keys};
use super::settled::Words;

/// Every sector of this PC is told once, in the order their turns went; the round is through behind the last one.
#[test]
fn every_own_sector_is_told_once_behind_its_turn() {
    let round = Round::<6>::new();
    assert!(round.is_through(), "nothing is to be told before a round begins");
    round.begin(false, |place| place % 2 == 1);
    assert!(!round.is_through() && round.waits(3) && !round.waits(2));
    assert!(round.now().is_none(), "no turn has gone yet");
    assert!(round.has_turned(5) && round.has_turned(1));
    assert!(!round.has_turned(5) && !round.has_turned(2), "told already, or another PC's");
    let mut told = Vec::new();
    while let Some(place) = round.now() {
        assert_eq!(round.now(), Some(place), "it is the same one until it is told");
        told.push(place);
        round.is_told();
    }
    assert_eq!(told, [5, 1]);
    assert!(!round.is_through(), "one waits for its turn still");
    assert!(round.has_turned(3) && !round.is_through());
    assert_eq!(round.now(), Some(3));
    assert!(!round.is_through());
    round.is_told();
    assert!(round.is_through());
}

/// A sector that went to somebody else before its turn is theirs to tell, or nobody's; another round begins from nothing.
#[test]
fn who_has_a_sector_no_longer_need_not_tell_it() {
    let round = Round::<4>::new();
    round.begin(false, |_| true);
    round.keep(|place| place != 2);
    assert!(!round.has_turned(2) && round.has_turned(0));
    round.begin(false, |place| place == 1);
    assert_eq!(round.now(), None, "what waited in the round before is forgotten");
    assert!(!round.waits(0) && round.waits(1));
    round.begin(false, |_| false);
    assert!(round.is_through());
}

/// For a resync no sector waits for its turn, and one that has it in the meantime is not told twice.
#[test]
fn a_resync_waits_for_no_turn() {
    let round = Round::<5>::new();
    round.begin(true, |place| place != 1);
    assert!((0..5).all(|place| !round.waits(place) && !round.has_turned(place)));
    let mut told = Vec::new();
    while let Some(place) = round.now() {
        told.push(place);
        round.is_told();
    }
    assert_eq!(told, [0, 2, 3, 4]);
    assert!(round.is_through());
}

/// A round that takes too long waits for nobody's turn: what is left is told behind what had its turn, and nothing twice.
#[test]
fn a_long_round_waits_no_longer() {
    assert!(!is_too_long(1000, 1000) && !is_too_long(1000, 1599) && is_too_long(1000, 1600));
    let round = Round::<5>::new();
    round.begin(false, |place| place != 1);
    assert!(round.has_turned(3) && round.now() == Some(3));
    round.waits_no_longer();
    assert!((0..5).all(|place| !round.waits(place) && !round.has_turned(place)));
    let mut told = Vec::new();
    while let Some(place) = round.now() {
        told.push(place);
        round.is_told();
    }
    assert_eq!(told, [3, 0, 2, 4]);
    assert!(round.is_through());
}

/// All PCs compare the records by one number: another one for another piece, sector, step or order.
#[test]
fn the_sum_tells_every_record() {
    let of = |mark, tick, key, last| sum(0, &[1, 64, mark, tick, key, last, 0, 0]);
    let one = of(5, 700, 9, 0);
    for other in [of(6, 700, 9, 0), of(5, 701, 9, 0), of(5, 700, 8, 0), of(5, 700, 9, 1)] {
        assert_ne!(one, other);
    }
    assert_eq!(one, sum(0, &[2, 64, 5, 700, 9, 0, 0, 0]), "each PC counts its own pieces");
    assert!(names_none(&[0, 0, 0, 700, 600, 0, 0, 0]) && !names_none(&[1, 64, 5, 700, 9, 0, 0, 0]));
}

/// A pilot on the way to his seat has no script on any PC, and the round gives him none: X4 starts him on every PC in the step
/// he sits down. Whoever has one here or at the owner begins anew.
#[test]
fn who_is_on_the_way_to_the_seat_gets_no_script() {
    let mut room = [0; 20];
    assert_eq!(write_keys(&mut room, [7, 0x8005_0000_0000_0009].into_iter()), Some(16));
    let told = &room[..16];
    assert!(has_key(told, 7) && has_key(told, 0x8005_0000_0000_0009) && !has_key(told, 9));
    assert!(!has_key(&[], 0), "nobody is told");
    assert_eq!(write_keys(&mut room, [1, 2, 3].into_iter()), None, "there is no room for the third");
    assert!(!begins(true, Work::None), "neither has one");
    assert!(begins(true, Work::Other), "he sat down since it was written");
    assert!(begins(false, Work::None) && begins(false, Work::Script(1)), "the owner's has one");
}

/// What is done on some PCs alone leaves the numbers all PCs compare as they were.
#[test]
fn what_some_pcs_do_is_not_counted() {
    let [own, other] = [AtomicU64::new(3), AtomicU64::new(8)];
    uncounted([&own], || {
        own.store(7, Relaxed);
        other.store(9, Relaxed);
    });
    assert_eq!([own.load(Relaxed), other.load(Relaxed)], [3, 9]);
}

/// What is on its way in `is_somebody_idle`.
#[derive(Clone, Copy, PartialEq)]
enum Sent {
    /// The word of a slot.
    Word(u32),
    /// The people of a sector end their scripts,
    People,
    /// and it is handed over.
    Handed,
}

/// Two PCs save by the round; the second has told all from step `late` on. The first hands a sector over from step `starts`
/// on, for a player who waits for it or not. A record is `way` steps on its way. Was anybody without a script in the 35 steps
/// behind the one from which the save may be made? `holds`: as `holds` and `may_say` have it.
fn is_somebody_idle(starts: u64, late: u64, way: u64, is_awaited: bool, holds: bool) -> bool {
    const SINCE: u64 = 7;
    let pcs = [Words::new(), Words::new()];
    pcs.iter().for_each(|pc| pc.are_about(SINCE));
    let mut sent = Vec::<(u64, Sent)>::new();
    let (mut told, mut ended, mut begins, mut is_idle, mut from) = (false, false, 0, false, None);
    for step in 1..600 {
        for &(_, one) in sent.iter().filter(|&&(due, _)| due == step) {
            match one {
                Sent::Word(slot) => pcs.iter().for_each(|pc| pc.hear(slot, SINCE)),
                Sent::People => is_idle = true,
                Sent::Handed => (ended, begins) = (true, step + 5),
            }
        }
        if step == begins {
            is_idle = false;
        }
        for (slot, pc) in (1..).zip(&pcs) {
            let is_through = slot == 1 || step >= late;
            let ends_people = slot == 1 && told && !ended;
            if is_through && (!holds || may_say(pc, 0b11, ends_people)) {
                pc.say(0b11, |_| {
                    sent.push((step + way, Sent::Word(slot)));
                    true
                });
            }
        }
        if step >= starts && !told && !(holds && is_near(&pcs[0], 0b11, is_awaited)) {
            told = true;
            sent.extend([(step + way, Sent::People), (step + way + 60, Sent::Handed)]);
        }
        if from.is_none() && pcs[0].are_said(0b11) && !is_idle {
            from = Some(step);
        }
        match from {
            Some(from) if step > from + 35 => return false,
            Some(_) if is_idle => return true,
            _ => {}
        }
    }
    panic!("the save was never made")
}

/// v3-scripts, 25 Dec: an autosave made while a sector was handed over had all its people without a script, for good.
#[test]
fn nobody_is_without_a_script_when_the_save_is_made() {
    let mut without = 0;
    for starts in 1..150 {
        for (late, way) in [(1, 1), (1, 5), (60, 5), (60, 20), (3, 40)] {
            for is_awaited in [false, true] {
                assert!(
                    !is_somebody_idle(starts, late, way, is_awaited, true),
                    "a hand-over from {starts}, all told from {late}, {way} on the way, awaited {is_awaited}"
                );
                without += u32::from(is_somebody_idle(starts, late, way, is_awaited, false));
            }
        }
    }
    assert!(without > 100, "without the hold it happens: {without}");
}
