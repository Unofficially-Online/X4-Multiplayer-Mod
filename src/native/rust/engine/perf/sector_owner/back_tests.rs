//! Tests of the way back into the step's check.
extern crate std;

use std::{string::String, vec::Vec};

use x4::{Cell, Row};

use super::back::{self, AGAIN, APART, OUT, SAME, next, set, verdict, write};
use super::plan::{Named, Plan};
use super::travel::{read_joined, write_joined};
use super::values::sum;

/// Four sectors with owners that change; the second and the last have one.
fn plan() -> Plan {
    let plan = Plan::new();
    plan.take(b"far@700").expect("the rule");
    let named = |key, slot| Named { key, slot, cluster: key, objects: 1 };
    assert!(plan.fill(&[named(1, 0), named(2, 1), named(3, 0), named(4, 2)]));
    plan
}

/// A sector is out of the check from its first owner on, and how its ships fly is in it again when all have found it the
/// same; what was not the same is not looked at again before it has had another owner.
#[test]
fn a_sector_comes_back_when_it_is_the_same() {
    let plan = plan();
    let outside = |plan: &Plan| [1, 2, 3, 4, 5].map(|key| plan.is_unseen(key));
    assert_eq!(outside(&plan), [false, true, false, true, false]);
    assert_eq!(next(&plan, |_| true), None);
    plan.give(1, 0);
    plan.give(3, 0);
    assert_eq!(outside(&plan), [false, true, false, true, false]);
    assert_eq!((next(&plan, |_| true), next(&plan, |place| place != 1)), (Some(1), Some(3)));
    plan.set_outside(1, AGAIN);
    plan.set_outside(3, APART);
    assert_eq!((outside(&plan), next(&plan, |_| true)), ([false, false, false, true, false], None));
    plan.give(3, 1);
    plan.give(3, 0);
    assert_eq!((plan.outside(3), next(&plan, |_| true)), (OUT, Some(3)));
    // By the switch it may be the same and stay out.
    plan.set_outside(3, SAME);
    assert!(plan.is_unseen(4) && next(&plan, |_| true).is_none());
}

/// THE FAULT (02999a-2-01): no sector that had an owner once was ever checked again, and a ship in a player's own sector flew
/// 33 km from where the other PC had it. A sector whose ships were the same when it opened is checked from that step on, and
/// nobody has to compare it. What was made in it while it had an owner has another number on each PC: for the list of the
/// world's things, the meshes and the players' clicks it stays outside.
#[test]
fn a_sector_that_opened_the_same_is_checked_at_once() {
    let plan = plan();
    plan.give(1, 0);
    assert!(plan.is_unseen(2) && next(&plan, |_| true) == Some(1), "nobody knows what it is like");
    plan.set_outside(1, AGAIN);
    assert!(!plan.is_unseen(2) && next(&plan, |_| true).is_none());
    assert!(plan.is_outside(2) && !plan.is_outside(1) && !plan.is_unseen(1));
    plan.give(1, 2);
    assert!(plan.is_unseen(2), "it has an owner again");
}

/// THE FAULT: one PC opened two sectors as unlike, and another PC's count said 0. Every PC counts its word, and names the sector; for a
/// resync it is no fault.
#[test]
fn a_sector_that_opens_otherwise_is_counted_on_every_pc() {
    let says = || {
        let mut text = [0; 256];
        let mut row = Row::begin(&mut text);
        back::now_fields(&mut row);
        let length = row.finish();
        String::from_utf8_lossy(&text[..length]).into_owned()
    };
    back::opens_otherwise(0xf_1902, false);
    assert!(says().contains("sown_bk_loud=1 sown_bk_loud_last=f1902"), "{}", says());
    back::opens_otherwise(0x9_244c, true);
    assert!(says().contains("sown_bk_loud=1 sown_bk_loud_last=f1902"), "{}", says());
}

/// THE FAULT: the word 'opens as unlike' came when its sector had opened by itself, and what was raised in it was told to nobody. It is told now
/// and counted; the word of an equal opening always was, and is no fault.
#[test]
fn a_word_that_comes_too_late_is_counted() {
    let says = || {
        let mut text = [0; 256];
        let mut row = Row::begin(&mut text);
        back::now_fields(&mut row);
        let length = row.finish();
        String::from_utf8_lossy(&text[..length]).into_owned()
    };
    back::word_too_late(false, 40);
    assert!(says().ends_with("sown_bk_late_words=0 sown_bk_late_bytes=0"), "{}", says());
    back::word_too_late(true, 72);
    assert!(says().ends_with("sown_bk_late_words=1 sown_bk_late_bytes=72"), "{}", says());
}

/// All who play must have told it; who does not play is not waited for.
#[test]
fn everybody_who_plays_is_asked() {
    let mut told = [None; 9];
    assert_eq!((verdict(&told, 0), verdict(&told, 0b1)), (None, None));
    told[1] = Some(7);
    assert_eq!((verdict(&told, 0b1), verdict(&told, 0b11)), (Some(true), None));
    told[2] = Some(7);
    told[4] = Some(8);
    assert_eq!(
        (verdict(&told, 0b11), verdict(&told, 0b1011), verdict(&told, 0b111)),
        (Some(true), Some(false), None)
    );
}

/// The number for what is written of a person tells every word, their order and how many they are.
#[test]
fn a_number_for_some_words() {
    let of = |words: &[u32]| sum(&words.iter().map(|&word| Cell::new(word)).collect::<Vec<_>>());
    assert_eq!(of(&[1, 2]), of(&[1, 2]));
    let all = [of(&[1, 2]), of(&[2, 1]), of(&[1, 2, 0]), of(&[1]), of(&[])];
    assert!((0..all.len()).all(|at| !all[..at].contains(&all[at])));
}

/// Whoever joins leaves out what the others leave out, and does not play on with other sectors than theirs.
#[test]
fn who_joins_checks_the_same_sectors() {
    let there = plan();
    there.give(1, 0);
    there.set_outside(3, APART);
    there.set_outside(2, AGAIN);
    let mut text = [0; 64];
    let length = write_joined(&there, [0b110, 0b100], &mut text).expect("room");
    let (slots, sum, letters) = read_joined(&text[..length]).expect("its own form");
    assert_eq!((slots, sum, letters), ([0b110, 0b100], there.sum(), &b"0142"[..]));
    let here = Plan::new();
    here.take(b"far@700").expect("the rule");
    let named = |key| Named { key, slot: 0, cluster: key, objects: 2 };
    assert!(here.fill(&[named(1), named(2), named(3), named(4)]));
    assert_eq!(set(&here, letters), Some(()));
    for asks in [Plan::is_outside, Plan::is_unseen] {
        assert_eq!([1, 2, 3, 4].map(|key| asks(&here, key)), [1, 2, 3, 4].map(|key| asks(&there, key)));
    }
    for wrong in [&b"010"[..], b"01020", b"0105", b"01 2"] {
        assert_eq!(set(&here, wrong), None);
    }
    assert!(read_joined(b"6.4.").is_none() && read_joined(b"6.x.1.0").is_none());
    assert!(write_joined(&there, [0, 0], &mut text[..5]).is_none());
    assert_eq!(write(&there, &mut text), Some(4));
}
