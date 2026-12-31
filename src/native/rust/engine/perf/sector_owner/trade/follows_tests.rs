//! Whose offers follow a deal's record, without X4.
use super::deal::NOT_BOOKED;
use super::follows::{who_moves, who_offers};
use super::{AIR, CLAIM, END, FIELD, HAND, KINDS, MADE, NEW, RENEW, RENEWS, START, STOCK, halves};

/// The station (2) a ship (3) has a deal with offers something else when it is booked, and only then.
#[test]
fn a_booking_changes_the_offers() {
    let made = |marks: u32| [1, 2, 3, 4, 500, halves(60, 60), marks.into(), 0];
    // Above the marks stand X4's answers, whether the station buys, and where the ware comes from.
    assert_eq!(who_offers(MADE, &made(0)), [2, 0]);
    let mut answers = made(5);
    answers[6] |= 0x3ff << 32;
    assert_eq!(who_offers(MADE, &answers), [2, 0]);
    assert_eq!(who_offers(MADE, &made(NOT_BOOKED)), [0; 2]);
    assert_eq!(who_moves(MADE, &made(0)), [0; 2]);
}

/// A transfer of 2 with 3 counts the wares of both. Behind it only 2 renews, as X4 does it, and only when the script asked
/// for that; how much moves says nothing of it.
#[test]
fn a_transfer_counts_the_wares_of_both() {
    let start = |how: u32| [1, 2, 3, halves(0x100, how), 500, 2, 3, 0];
    assert_eq!(who_moves(START, &start(0)), [2, 3]);
    assert_eq!(who_offers(START, &start(5)), [0; 2]);
    assert_eq!(who_offers(START, &start(RENEWS | 5)), [2, 0]);
}

/// The end of a trade frees what was still booked for it, at the seller (3), at the buyer (4), or nowhere: its goods had come.
#[test]
fn an_end_frees_what_was_booked() {
    let end = |booked: u64| [1, 2, 3, 4, booked, 0, 0, 0];
    assert_eq!([0, 1, 2, 3].map(|own| who_offers(END, &end(own))), [[0; 2], [3, 0], [0, 4], [3, 4]]);
    assert_eq!(who_moves(END, &end(3)), [0; 2]);
}

/// A booking by hand is about its station. All others offer what they did, or renew by themselves.
#[test]
fn no_other_record_renews() {
    let numbers = [1, 2, 3, u64::MAX, u64::MAX, 6, 0, 8];
    assert_eq!(who_offers(HAND, &numbers), [1, 0]);
    for kind in (KINDS[0]..=KINDS[1]).filter(|kind| ![MADE, START, END, HAND].contains(kind)) {
        assert_eq!((who_offers(kind, &numbers), who_moves(kind, &numbers)), ([0; 2], [0; 2]), "{kind}");
    }
    assert!([NEW, FIELD, RENEW, CLAIM, STOCK, AIR].iter().all(|kind| (KINDS[0]..=KINDS[1]).contains(kind)));
}
