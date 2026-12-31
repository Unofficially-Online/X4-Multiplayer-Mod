//! The clock of the kinds of records.
extern crate std;
use core::sync::atomic::Ordering::Relaxed;
use std::vec;

use x4::Row;

use super::kinds::{Kinds, write};

/// The dearest stands first, whatever its number is; the longest of a kind keeps its step.
#[test]
fn the_dearest_kinds_are_named_first() {
    let kinds = Kinds::new();
    assert_eq!(kinds.dearest().1, 0);
    for (kind, ns, tick) in
        [(69, 5_000, 10), (1, 9_000, 11), (69, 7_000, 12), (33, 1_000, 13), (69, 6_000, 14)]
    {
        kinds.count(kind, ns, tick);
    }
    let (named, count) = kinds.dearest();
    assert_eq!(&named[..count], [69, 1, 33]);
    assert_eq!(
        (kinds.many[69].load(Relaxed), kinds.longest[69].load(Relaxed), kinds.at[69].load(Relaxed)),
        (3, 7_000, 12)
    );
    assert_eq!(kinds.slow.load(Relaxed), 0);
    kinds.count(33, 200_000, 20);
    assert_eq!((kinds.slow.load(Relaxed), kinds.slow_ns.load(Relaxed)), (1, 200_000));
    assert_eq!(kinds.dearest().0[0], 33);
}

/// More kinds than the row names: the cheapest are left out.
#[test]
fn only_the_dearest_have_room() {
    let kinds = Kinds::new();
    (1..=40u8).for_each(|kind| kinds.count(kind, u64::from(kind) * 100, 1));
    let (named, count) = kinds.dearest();
    let first: [usize; 14] = core::array::from_fn(|place| 40 - place);
    assert_eq!((named, count), (first, 14));
    kinds.count(255, 1, 1); // every kind has a room of its own
    assert_eq!([127, 255].map(|kind: usize| kinds.many[kind].load(Relaxed)), [0, 1]);
}

/// The row names six codes of news at most, the dearest first, and says when there was none.
#[test]
fn the_dearest_news_are_written() {
    let row_of = |kinds: &Kinds| {
        let mut text = vec![0; 1 << 12];
        let mut row = Row::begin(&mut text);
        write(&mut row, kinds, 6);
        let length = row.finish();
        std::string::String::from_utf8(text[..length].to_vec()).expect("a row is letters")
    };
    let kinds = Kinds::new();
    assert_eq!(row_of(&kinds).trim(), "-");
    (1..=9u8).for_each(|code| kinds.count(code, u64::from(code) * 10_000, 70));
    let row = row_of(&kinds);
    assert!(row.trim().starts_with("9:1:90:90@70,8:1:80:80@70,"), "{row}");
    assert_eq!(row.matches('@').count(), 6, "{row}");
}
