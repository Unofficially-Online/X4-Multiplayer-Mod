//! What a PC lacks of a turn: until when the owner takes a thing for missing.
extern crate std;
use std::boxed::Box;

use super::absent::{Absent, LONG, is_bare, is_last, is_word};
use super::{checks, pieces, proofs, records};

/// A sector, and another one.
const SECTOR: [u64; 2] = [0x51, 0x52];
/// Things made in the session.
const THINGS: [u64; 3] = [1 << 63 | 1, 1 << 63 | 2, 1 << 63 | 3];
/// The others there: slots 2 and 3.
const OTHERS: u32 = 0b110;

/// A turn of the first sector with these new things in it.
fn told(all: &Absent<8>, turn: u64, fresh: &[u64]) {
    assert_eq!(all.told(SECTOR[0], turn, OTHERS, fresh.iter().copied(), |_| true), 0);
}

/// `slot` says in step `tick` that it lacks `keys` of the turn `turn`; how long the longest was missing.
fn heard(all: &Absent<8>, turn: u64, slot: u32, tick: u64, keys: &[u64]) -> u64 {
    let [over, longest] = all.heard((SECTOR[0], turn, false), (slot, tick, false), keys.iter().copied());
    assert_eq!(over, 0);
    longest
}

/// Who lacks each of them.
fn slots(all: &Absent<8>) -> [u32; 3] {
    THINGS.map(|key| all.slots(key))
}

/// Nobody has a new thing before they have said so, each for itself.
#[test]
fn a_new_thing_is_missing_until_each_pc_has_said_it_is_there() {
    let all = Absent::new();
    assert_eq!(slots(&all), [0; 3]);
    told(&all, 1, &THINGS[..2]);
    assert_eq!(slots(&all), [OTHERS, OTHERS, 0]);
    heard(&all, 1, 2, 10, &[]);
    assert_eq!(slots(&all), [0b100, 0b100, 0]);
    heard(&all, 1, 3, 11, &THINGS[1..2]);
    assert_eq!(slots(&all), [0, 0b100, 0]);
}

/// One that is named stays missing until a later turn's word does not name it, and an old thing can be named, too.
#[test]
fn a_named_thing_is_missing_until_a_later_word_does_not_name_it() {
    let all = Absent::new();
    told(&all, 1, &[]);
    heard(&all, 1, 2, 10, &THINGS[..1]);
    assert_eq!(slots(&all), [0b10, 0, 0]);
    heard(&all, 1, 3, 10, &[]);
    assert_eq!(slots(&all), [0b10, 0, 0], "another PC's word says nothing of this one");
    // It is told whole again, as something new: that makes nobody else lack it.
    told(&all, 2, &THINGS[..1]);
    assert_eq!(slots(&all), [0b10, 0, 0]);
    assert_eq!(heard(&all, 2, 2, 610, &THINGS[..1]), 0);
    told(&all, 3, &THINGS[..1]);
    assert_eq!(heard(&all, 3, 2, 1_210, &[]), 1_200);
    assert_eq!(slots(&all), [0; 3]);
}

/// THE FAULT (row 557): a laser tower lived on at its owner alone, a turn named it as missing, and nobody listened. One that is named
/// again so long after the first word stays missing, and is counted once.
#[test]
fn a_thing_that_is_named_again_long_after_stays_missing() {
    let all = Absent::new();
    let stays = |tick| all.stays(THINGS[0], SECTOR[0], tick);
    assert!(!stays(10), "nobody named it");
    told(&all, 1, &THINGS[..1]);
    assert!(!stays(10 + LONG), "nobody has said yet that it is not there");
    heard(&all, 1, 2, 10, &THINGS[..1]);
    assert!(!stays(10) && !stays(9 + LONG));
    told(&all, 2, &THINGS[..1]);
    heard(&all, 2, 2, 10 + LONG, &THINGS[..1]);
    assert!(stays(10 + LONG) && !stays(10 + LONG), "once");
    told(&all, 3, &THINGS[..1]);
    heard(&all, 3, 2, 10 + 2 * LONG, &THINGS[..1]);
    assert!(!stays(10 + 2 * LONG), "once, however often it is named");
}

/// One that came in between, as most do, is missing anew from the next word that names it.
#[test]
fn a_thing_that_came_in_between_does_not_stay_missing() {
    let all = Absent::new();
    told(&all, 1, &[]);
    heard(&all, 1, 2, 10, &THINGS[..1]);
    told(&all, 2, &THINGS[..1]);
    heard(&all, 2, 2, 500, &[]);
    told(&all, 3, &[]);
    heard(&all, 3, 2, 20 + LONG, &THINGS[..1]);
    assert!(!all.stays(THINGS[0], SECTOR[0], 20 + LONG));
    assert!(all.stays(THINGS[0], SECTOR[0], 20 + 2 * LONG));
    assert!(!all.stays(THINGS[0], SECTOR[1], 20 + 2 * LONG), "another sector");
}

/// What is named while the next turn is read already is not in that turn, maybe: the word about it does not say it is there.
#[test]
fn a_thing_named_while_the_next_turn_is_read_waits_for_the_one_after() {
    let all: Absent<8> = Absent::new();
    told(&all, 1, &[]);
    assert_eq!(all.heard((SECTOR[0], 1, true), (2, 10, false), THINGS[..1].iter().copied()), [0, 0]);
    told(&all, 2, &[]);
    heard(&all, 2, 2, 20, &[]);
    assert_eq!(slots(&all), [0b10, 0, 0]);
    told(&all, 3, &THINGS[..1]);
    heard(&all, 3, 2, 30, &[]);
    assert_eq!(slots(&all), [0; 3]);
}

/// A word about an older turn names what is missing, and does not say that the rest is there.
#[test]
fn a_late_word_only_names() {
    let all: Absent<8> = Absent::new();
    told(&all, 1, &THINGS[..1]);
    told(&all, 2, &THINGS[..1]);
    assert_eq!(all.heard((SECTOR[0], 2, false), (2, 10, true), THINGS[1..2].iter().copied()), [0, 0]);
    assert_eq!(slots(&all), [OTHERS, 0b10, 0]);
    // The turn told last may not have had it: the word about that one does not say it is there.
    heard(&all, 2, 2, 12, &[]);
    assert_eq!(slots(&all), [0b100, 0b10, 0]);
}

/// A word is about its own sector; and a thing that lies elsewhere, or is gone, is not that sector's any more.
#[test]
fn a_word_is_about_one_sector() {
    let all: Absent<8> = Absent::new();
    told(&all, 1, &THINGS[..1]);
    let other = |fresh: &[u64]| all.told(SECTOR[1], 1, OTHERS, fresh.iter().copied(), |_| true);
    assert_eq!(other(&THINGS[1..2]), 0);
    heard(&all, 1, 2, 10, &[]);
    heard(&all, 1, 3, 10, &[]);
    assert_eq!(slots(&all), [0, OTHERS, 0]);
    // It has come into the first sector, and is told there for the first time.
    told(&all, 2, &THINGS[1..2]);
    heard(&all, 2, 3, 20, &[]);
    assert_eq!(slots(&all), [0, 0b10, 0]);
    assert_eq!(all.told(SECTOR[0], 3, OTHERS, [].into_iter(), |key| key != THINGS[1]), 0);
    assert_eq!(slots(&all), [0; 3]);
}

/// A turn that comes back when a newer one was told already gives no mark: a word about it says nothing of the newer one.
#[test]
fn a_turn_behind_which_another_was_told_is_not_the_last() {
    assert!(is_last(600, 600) && !is_last(600, 603) && is_last(603, 603));
    assert!(is_last(600, 0), "nothing is lacked then");
}

/// What there is no room for is counted, and what is known stays.
#[test]
fn what_has_no_room_is_counted() {
    let all: Absent<2> = Absent::new();
    assert_eq!(all.told(SECTOR[0], 1, OTHERS, THINGS.into_iter(), |_| true), 1);
    assert_eq!(THINGS.map(|key| all.slots(key)), [OTHERS, OTHERS, 0]);
    assert_eq!(all.heard((SECTOR[0], 1, false), (2, 10, false), THINGS.into_iter()), [1, 0]);
    assert_eq!(THINGS.map(|key| all.slots(key)), [OTHERS, OTHERS, 0]);
}

/// A whole battle is told for the first time at once: each of its things is missing until its own word is there, whatever goes from
/// among them, and is found by its key alone.
#[test]
fn a_battle_is_missing_thing_by_thing() {
    const MANY: u64 = 3_284;
    let all: Box<Absent<4096>> = Box::new(Absent::new());
    // As keys are made: the step above, forty bits below.
    let key = |thing: u64| 1 << 63 | (2_800 + thing % 7) << 40 | thing * 0x9e37_79b9 % (1 << 40);
    let count = |slots: u32| (0..MANY).filter(|&thing| all.slots(key(thing)) == slots).count() as u64;
    assert_eq!(all.told(SECTOR[0], 1, OTHERS, (0..MANY).map(key), |_| true), 0);
    assert_eq!(count(OTHERS), MANY);
    let lacks = |thing: &u64| thing % 101 == 3;
    let named = (0..MANY).filter(lacks).count() as u64;
    assert_eq!(all.heard((SECTOR[0], 1, false), (2, 10, false), (0..MANY).filter(lacks).map(key)), [0, 0]);
    assert_eq!([count(OTHERS), count(0b100)], [named, MANY - named]);
    assert_eq!(all.heard((SECTOR[0], 1, false), (3, 11, false), [].into_iter()), [0, 0]);
    // What was named is asked for in the next turn, from both.
    assert_eq!([count(OTHERS), count(0)], [named, MANY - named]);
    // Half of what is left has gone from the sector.
    assert_eq!(all.told(SECTOR[0], 2, OTHERS, [].into_iter(), |own| own % 2 == 0), 0);
    let stays = (0..MANY).filter(lacks).filter(|&thing| key(thing) % 2 == 0).count() as u64;
    assert!(stays != 0 && stays != named);
    assert_eq!([count(OTHERS), count(0)], [stays, MANY - stays]);
}

/// A word that names nothing has no piece, so it waits for none: here there is no lane, and a record with a piece never goes.
#[test]
fn a_word_that_names_nothing_leaves_at_once() {
    let mut word = [0; 8];
    word[pieces::PART] = 1 << 9;
    assert!(is_bare(&word) && pieces::is_held(records::SUMS, &word));
    word[pieces::BYTES_AT] = 8;
    assert!(is_word(&word) && !is_bare(&word) && !pieces::is_held(records::SUMS, &word));
    // The other sums always have one.
    assert!(!is_bare(&[0; 8]) && !pieces::is_held(records::SUMS, &[0; 8]));
}

/// Three kinds of numbers share one kind of record: each is one of them alone.
#[test]
fn a_word_is_told_apart_from_the_other_sums() {
    let mut word = [0; 8];
    word[pieces::KEY] = SECTOR[0];
    word[pieces::MORE] = 0xabcd;
    assert!(!is_word(&word));
    word[pieces::PART] = 1 << 9;
    assert!(is_word(&word) && !proofs::is_told(&word));
    // `checks` asks its MORE alone: it is asked behind this one.
    assert_ne!(checks::answers(&word), 0);
    for owner in 0..=8 {
        word[pieces::PART] = owner;
        assert!(!is_word(&word));
        word[pieces::PART] |= 1 << 8;
        assert!(!is_word(&word) && proofs::is_told(&word));
    }
}
