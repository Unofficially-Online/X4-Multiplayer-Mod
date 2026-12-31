//! Which sector a signal X4 delivers later came from.
use super::late::{Notes, at_once, enters, event, handed_on, leaves, sender};
use super::local;

/// A signal is its sector's when it is delivered, once; another one at the same address or time is nobody's.
#[test]
fn a_signal_is_its_senders_once() {
    let notes = Notes::new();
    assert_eq!(notes.take(0x10, 5.0), 0);
    assert!(notes.add(0x10, 5.01, 7, 5.0) && notes.add(0x20, 6.0, 8, 5.0));
    assert_eq!(notes.take(0x10, 5.0), 0, "due at another time");
    assert_eq!(notes.take(0x20, 5.01), 0, "another event");
    assert_eq!([notes.take(0x10, 5.01), notes.take(0x10, 5.01)], [7, 0]);
    assert_eq!(notes.take(0x20, 6.0), 8);
}

/// What X4 never delivered makes room for others, but not before its time is over.
#[test]
fn room_comes_back() {
    let notes = Notes::new();
    let sent = (1..).take_while(|&event| notes.add(event, 10.0, 7, 9.0)).count();
    assert!(sent > 100);
    assert!(!notes.add(0x1000, 11.0, 8, 10.5), "all may still come");
    assert!(notes.add(0x1000, 12.5, 8, 11.5));
    assert_eq!(notes.take(0x1000, 12.5), 8);
    assert_eq!(notes.take(sent, 10.0), 7);
}

/// An event of another player that is handed on behind its delivery has its source there, and nothing of it stays behind.
#[test]
fn what_is_handed_on_has_its_source() {
    leaves(enters(0x10, 0));
    assert_eq!((local::source(), event()), (0, 0), "the delivery is over");
    let mut heard = (0, 0, None);
    handed_on(0x7000, 0x10, || heard = (local::source(), event(), sender()));
    assert_eq!(heard, (0x7000, 0x10, None));
    assert_eq!((local::source(), event(), sender()), (0, 0, None));
    leaves(enters(0x20, 7));
    handed_on(0x7000, 0x20, || heard = (local::source(), event(), sender()));
    assert_eq!(heard, (0x7000, 0x20, Some(7)), "from the sector that sent it");
    handed_on(0x7000, 0x30, || heard = (local::source(), event(), sender()));
    assert_eq!(heard, (0x7000, 0x30, None), "not the event delivered last");
    raised_at_once(); // in one test: both go by what X4 is at
}

/// What is raised for another player in the moment it happens comes from that player, in the middle of another event, too, and
/// that one goes on behind it as before. Where the delivery is handed on its sender stays.
fn raised_at_once() {
    let now = || (local::source(), event(), sender());
    let outer = local::event(0x5000);
    let before = enters(0x10, 7);
    let mut heard = (0, 0, None);
    at_once(0x7000, 0x20, || heard = now());
    assert_eq!(heard, (0x7000, 0x20, None));
    assert_eq!(now(), (0x5000, 0x10, Some(7)), "the other one goes on");
    at_once(0x5000, 0x10, || heard = now());
    assert_eq!(heard, (0x5000, 0x10, Some(7)), "said already");
    at_once(0, 0x30, || heard = now());
    assert_eq!(heard, (0x5000, 0x10, Some(7)), "nobody sits there");
    leaves(before);
    local::event(outer);
}
