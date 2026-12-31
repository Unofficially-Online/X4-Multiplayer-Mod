//! A line of the logbook on its way, a text that is cut, and who sees a message.
extern crate std;
use std::{string::String, vec::Vec};

use x4::{Address, Cell};

use super::player_news::{LETTERS, LINE, Line, go, others};
use super::values::{self, Reader, Writer};

/// Words of one piece of news, behind the count of them (`news`).
const WORDS: usize = 256 - 1;

/// The bytes of `line` with `texts`, for the object `key`; None: they do not fit into one piece of news.
fn told(line: &Line, key: u64, texts: [&[u8]; 4]) -> Option<Vec<u8>> {
    let room = [const { Cell::new(0) }; WORDS];
    let mut out = Writer::new(&room, |_| None, |_| ());
    line.write(&mut out, key, texts);
    Some(room[..out.end()?].iter().flat_map(|word| word.get().to_le_bytes()).collect())
}

/// The line comes back as it was told, with the key in the place of the owner's number, and the longest one fits.
#[test]
fn a_line_is_read_as_it_was_told() {
    let line = Line {
        category: 3,
        click: 2,
        is_marked: true,
        object: 0x1234,
        place: [1, 2, 3, 4],
        money: [(-500_i64) as u64, 7],
    };
    let long = LETTERS.map(|most| "x".repeat(most));
    let short = ["a title", "", "\u{e9}", "player"].map(String::from);
    for texts in [long, short] {
        let texts = texts.each_ref().map(|text: &String| text.as_bytes());
        let bytes = told(&line, 0xabcd, texts).expect("it fits");
        let mut from = Reader(&bytes);
        assert_eq!(from.word(), Some(LINE));
        let (own, letters) = Line::read(&mut from).expect("it is whole");
        assert_eq!((own, letters), (Line { object: 0xabcd, ..line }, texts));
        assert!(from.0.is_empty());
        assert!(Line::read(&mut Reader(&bytes[4..bytes.len() - 4])).is_none(), "its end is missing");
    }
    assert!(told(&line, 0, [&[b'x'; 600]; 4]).is_none());
    assert!(go(99, Reader(&[])).is_none(), "nobody tells such news");
}

/// A text that is too long ends before a letter that would be cut in two.
#[test]
fn a_long_text_is_cut_between_two_letters() {
    let cut = |text: &str, most: usize| {
        let own = values::string(text.as_bytes());
        let letters = values::first_letters(Address::new(own.as_ptr().expose_provenance()), most);
        String::from_utf8(letters.bytes().to_vec()).expect("whole letters")
    };
    assert_eq!(cut("arrived", 40), "arrived");
    assert_eq!(cut("arrived", 7), "arrived");
    assert_eq!(cut("arrived", 3), "arr");
    assert_eq!(cut("abc\u{20ac}", 5), "abc");
    assert_eq!(cut("abc\u{20ac}", 6), "abc\u{20ac}");
    assert_eq!(cut("\u{20ac}", 1), "");
    assert_eq!(cut(&"\u{e9}".repeat(20), 31), "\u{e9}".repeat(15));
}

/// A message goes to those who see it, and not to the PC that has shown it itself.
#[test]
fn a_message_goes_to_the_others_who_see_it() {
    assert_eq!(others(1, |slot| slot == 2), 0b10);
    assert_eq!(others(2, |slot| slot == 2), 0, "the ship is the owner's");
    assert_eq!(others(2, |slot| slot <= 3), 0b101);
}
