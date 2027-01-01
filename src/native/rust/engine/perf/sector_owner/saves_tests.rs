//! Tests of the round before an autosave: what a PC tells in it, and what stays the same on every PC.
extern crate std;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::vec::Vec;

use super::events::uncounted;
use super::pilot::Work;
use super::saves::{
    Round, are_in_the_way, begins, has_key, is_near, is_too_long, may_say, names_none, sum, write_keys,
};
use super::settled::Words;
use super::waits_first::is_due;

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

/// What is on its way in `Scene::plays`.
#[derive(Clone, Copy, PartialEq)]
enum Sent {
    /// The word of a slot, about a step.
    Word(u32, u64),
    /// The people of a sector end their scripts,
    People,
    /// it is handed over,
    Handed,
    /// and the PC that holds it back says so, with the step its word was about.
    Back(u64),
}

/// Two PCs save by the round; the second has told all from step `late` on. The first hands a sector over from step `starts`
/// on, for a player who waits for it or not. A record is `way` steps on its way.
#[derive(Clone, Copy)]
struct Scene {
    starts: u64,
    late: u64,
    way: u64,
    is_awaited: bool,
    /// As `holds` and `may_say` have it.
    holds: bool,
    /// As `takes_back` has it.
    takes_back: bool,
    /// A sector of the second PC stands shut from the first step on, for the ship of the player who waits is in it, and all its
    /// people have yet to begin (row 624).
    stands: bool,
}

impl Scene {
    /// The step in which the sector is handed over, and whether anybody was without a script in the 35 steps behind the one from which
    /// the save may be made; None: that never came.
    fn plays(self) -> (Option<u64>, Option<bool>) {
        let pcs = [Words::new(), Words::new()];
        pcs.iter().for_each(|pc| pc.are_about(7));
        let mut sent = Vec::<(u64, Sent)>::new();
        let (mut told, mut handed, mut begins, mut from) = (false, None, 0, None);
        let mut idle = [false, self.stands];
        let mut asked = 0;
        for step in 1..900 {
            for &(_, one) in sent.iter().filter(|&&(due, _)| due == step) {
                match one {
                    Sent::Word(slot, since) => pcs.iter().for_each(|pc| pc.hear(slot, since)),
                    Sent::People => idle[0] = true,
                    Sent::Handed => (handed, begins) = (Some(step), step + 5),
                    Sent::Back(since) => {
                        let yet = u64::from(idle != [false; 2]);
                        if are_in_the_way(&pcs[0], [since, 0b11, yet]) {
                            pcs.iter().for_each(|pc| pc.are_about(1_000 + step));
                        }
                    }
                }
            }
            if step == begins {
                idle = [false; 2];
            }
            let waits = self.is_awaited && step >= self.starts && handed.is_none();
            for (slot, pc) in (1..).zip(&pcs) {
                let is_through = slot == 1 || step >= self.late;
                let ends_people = slot == 1 && told && handed.is_none();
                let is_awaited = self.takes_back && slot == 1 && waits;
                if is_through && (!self.holds || may_say(pc, 0b11, ends_people, is_awaited)) {
                    pc.say(0b11, |since| {
                        sent.push((step + self.way, Sent::Word(slot, since)));
                        true
                    });
                }
            }
            let is_held = self.holds && is_near(&pcs[0], 0b11, self.is_awaited);
            if step >= self.starts && !told && is_held && waits && self.takes_back && is_due(asked, step) {
                asked = step;
                sent.push((step + self.way, Sent::Back(pcs[0].about())));
            }
            if step >= self.starts && !told && !is_held {
                told = true;
                sent.extend([(step + self.way, Sent::People), (step + self.way + 60, Sent::Handed)]);
            }
            if from.is_none() && pcs[0].are_said(0b11) && idle == [false; 2] {
                from = Some(step);
            }
            match from {
                Some(from) if step > from + 35 => return (handed, Some(false)),
                Some(_) if idle != [false; 2] => return (handed, Some(true)),
                _ => {}
            }
        }
        (handed, None)
    }
}

/// From which step on all is told, and how long a record is on its way.
const WAYS: [(u64, u64); 5] = [(1, 1), (1, 5), (60, 5), (60, 20), (3, 40)];

/// v3-scripts, 25 Dec: an autosave made while a sector was handed over had all its people without a script, for good.
#[test]
fn nobody_is_without_a_script_when_the_save_is_made() {
    let mut without = 0;
    for starts in 1..150 {
        for (late, way) in WAYS {
            for (is_awaited, takes_back) in [(false, false), (true, false), (true, true)] {
                let own = Scene { starts, late, way, is_awaited, holds: true, takes_back, stands: false };
                assert_eq!(
                    own.plays().1,
                    Some(false),
                    "a hand-over from {starts}, all told from {late}, {way} on the way, awaited {is_awaited}, {takes_back}"
                );
                without +=
                    u32::from(Scene { holds: false, takes_back: false, ..own }.plays().1 == Some(true));
            }
        }
    }
    assert!(without > 100, "without the hold it happens: {without}");
}

/// THE FAULT (row 624, r60on-dayCr-0595w28-1): a player's ship stood in a shut sector and waited for one of the other PC, that PC waited for
/// the save, and the save for the people of the shut sector: 4,671 steps. Now the sector is handed over whenever they come, and the save is
/// made behind it with everybody at work.
#[test]
fn who_waits_for_a_sector_does_not_wait_for_the_save() {
    let mut stood = 0;
    for starts in 1..150 {
        for (late, way) in WAYS {
            let own =
                Scene { starts, late, way, is_awaited: true, holds: true, takes_back: true, stands: true };
            let (handed, is_idle) = own.plays();
            let least = starts + way + 60;
            assert!(
                handed == Some(least) || handed == Some(least + way),
                "from {starts}, {late}, {way}: {handed:?}"
            );
            assert_eq!(is_idle, Some(false), "from {starts}, {late}, {way}: the save is made, and is whole");
            stood += u32::from(Scene { takes_back: false, ..own }.plays() == (None, None));
        }
    }
    assert!(stood > 100, "as it was they waited for each other for good: {stood}");
}
