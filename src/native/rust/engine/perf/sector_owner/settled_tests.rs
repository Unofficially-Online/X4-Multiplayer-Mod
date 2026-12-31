//! Tests of `settled`.
use x4::Row;

use super::settled::{self, Words};

/// Slots 1 and 2.
const BOTH: u32 = 0b11;

/// Say what is due on each of `pcs`, and let every PC hear it.
fn round(pcs: &[Words; 2], there: u32) -> u32 {
    let mut said = 0;
    for (slot, pc) in (1..).zip(pcs) {
        pc.say(there, |since| {
            said |= 1 << (slot - 1);
            pcs.iter().for_each(|to| to.hear(slot, since));
            true
        });
    }
    said
}

#[test]
fn all_say_it_twice_and_the_second_time_when_the_first_is_done() {
    let pcs = [Words::new(), Words::new()];
    assert_eq!(round(&pcs, BOTH), 0, "sectors have owners");
    pcs.iter().for_each(|pc| pc.are_about(700));
    // The first PC's word waits for a long time: the second says nothing more until it is done.
    pcs[1].say(BOTH, |since| {
        pcs.iter().for_each(|to| to.hear(2, since));
        true
    });
    pcs[1].say(BOTH, |_| panic!("the first PC has not said it"));
    assert!(pcs.iter().all(|pc| !pc.are_said(BOTH)));
    assert_eq!(round(&pcs, BOTH), 0b11, "the first PC, and then the second its next one");
    assert!(pcs.iter().all(|pc| !pc.are_said(BOTH)));
    assert_eq!(round(&pcs, BOTH), 0b01);
    assert!(pcs.iter().all(|pc| pc.are_said(BOTH)));
    assert_eq!(round(&pcs, BOTH), 0, "nothing more");
}

#[test]
fn a_word_about_another_step_counts_for_nobody() {
    let words = Words::new();
    words.are_about(700);
    words.hear(1, 640);
    words.hear(0, 700);
    words.hear(9999, 700);
    words.say(0b1, |since| {
        assert_eq!(since, 700);
        false // no room: it is said the next time
    });
    for _ in 0..2 {
        words.say(0b1, |since| {
            words.hear(1, since);
            true
        });
    }
    assert!(words.are_said(0b1) && !words.are_said(BOTH));
    // A sector had an owner in between.
    words.are_about(0);
    assert!(!words.are_said(0b1));
    words.are_about(900);
    words.hear(1, 700);
    assert!(!words.are_said(0b1));
}

#[test]
fn who_has_left_is_not_waited_for() {
    let words = Words::new();
    words.are_about(700);
    (0..2).for_each(|_| words.hear(1, 700));
    assert!(!words.are_said(BOTH));
    assert!(words.are_said(0b1));
    assert!(!words.are_said(0), "nobody is there");
}

/// Whoever joins hears nothing said before the save: from there on all count the same, also a word still on its way then.
#[test]
fn who_joins_counts_like_all_others() {
    let pcs = [Words::new(), Words::new()];
    pcs[0].are_about(700);
    pcs[0].hear(1, 700);
    // The save is made, and the second PC plays with it; the first one's second word is done now.
    pcs[0].are_about(0);
    pcs.iter().for_each(|pc| pc.are_about(700));
    pcs.iter().for_each(|pc| pc.hear(1, 700));
    assert!(pcs.iter().all(|pc| !pc.are_said(0b01) && !pc.are_said(BOTH)));
    let rounds = [(); 4].map(|()| round(&pcs, BOTH));
    assert!(pcs.iter().all(|pc| pc.are_said(BOTH)), "said {rounds:?}");
}

/// A save that goes on without somebody's word is asked for in more than one step, and is one all the same.
#[test]
fn a_save_without_a_word_is_counted_once() {
    let now = || {
        let mut out = [0; 64];
        let mut row = Row::begin(&mut out);
        settled::more_fields(&mut row);
        let length = row.len();
        let text = core::str::from_utf8(&out[..length]).unwrap();
        text.trim().trim_start_matches("sown_tr_unsaid=").parse::<u64>().unwrap()
    };
    let before = now();
    [700, 700, 700].into_iter().for_each(settled::goes_unsaid);
    assert_eq!(now(), before + 1);
    settled::goes_unsaid(1_900);
    assert_eq!(now(), before + 2);
}
