//! The sums of what scripts write down, in a test's row.
extern crate std;

use std::string::String;

use x4::Row;

use super::wrote::{Sums, Things};

/// The row of `all`, each a name and a number, added in this order.
fn row_of(all: &[(u32, u64)]) -> String {
    let sums: Sums<8> = Sums::new();
    all.iter().for_each(|&(name, what)| sums.add(name, what));
    let mut text = [0u8; 256];
    let mut row = Row::begin(&mut text);
    sums.take(&mut row, "s");
    let length = usize::try_from(row.end()).expect("it has room");
    String::from_utf8(text[..length].to_vec()).expect("letters")
}

/// The order things are written in does not show, what is written does, and at the place of the script alone.
#[test]
fn only_what_is_written_shows() {
    let one = row_of(&[(1, 5), (2, 7), (9, 6)]);
    assert_eq!(one, row_of(&[(9, 6), (2, 7), (1, 5)]));
    assert_eq!(one.trim_start(), "s=1:b,2:7,");
    assert_ne!(one, row_of(&[(1, 5), (2, 8), (9, 6)]));
}

/// Once shown, the sums begin anew.
#[test]
fn a_step_does_not_hold_the_one_before() {
    let sums: Sums<4> = Sums::new();
    sums.add(3, 1);
    let show = || {
        let mut text = [0u8; 64];
        let mut row = Row::begin(&mut text);
        sums.take(&mut row, "s");
        let length = usize::try_from(row.end()).expect("it has room");
        String::from_utf8(text[..length].to_vec()).expect("letters")
    };
    assert_eq!([show().contains(':'), show().contains(':')], [true, false]);
}

/// What `all` shows, and whether there was something.
fn shown(all: &Things<2>) -> (String, bool) {
    let mut text = [0u8; 256];
    let mut row = Row::begin(&mut text);
    let is_any = all.take(&mut row);
    let length = usize::try_from(row.end()).expect("it has room");
    (String::from_utf8(text[..length].to_vec()).expect("letters"), is_any)
}

/// A thing stands there once however many scripts hear of it, and twice when two things were said of it; what has no place
/// and what has no key is counted.
#[test]
fn a_thing_is_named_with_what_was_said_of_it() {
    let all: Things<2> = Things::new();
    [[0xa1, 5, 7, 0], [0xa1, 5, 7, 0], [0xa1, 7, 9, 0]].into_iter().for_each(|said| all.add(said));
    [[0xb2, 1, 2, 0], [0, 1, 2, 0]].into_iter().for_each(|said| all.add(said));
    let (row, is_any) = shown(&all);
    assert!(is_any);
    assert_eq!(row.trim_start(), "of=a1:5:7:0,a1:7:9:0, left=2");
}

/// Once shown it is empty, and an empty one says so.
#[test]
fn things_of_the_step_before_are_gone() {
    let all: Things<2> = Things::new();
    all.add([0xa1, 5, 7, 0]);
    assert!(shown(&all).1);
    let (row, is_any) = shown(&all);
    assert!(!is_any);
    assert_eq!(row.trim_start(), "of= left=0");
}

/// What has no key gets a row all the same: that there was something is what a reader looks for.
#[test]
fn a_thing_without_a_key_is_not_silent() {
    let all: Things<2> = Things::new();
    all.add([0, 5, 7, 0]);
    let (row, is_any) = shown(&all);
    assert!(is_any);
    assert_eq!(row.trim_start(), "of= left=1");
}
