//! A talk on its way.
extern crate std;
use std::vec::Vec;

use x4::Cell;

use super::talks::{CODE, LETTERS, Talk, go};
use super::values::{Reader, Writer};

/// Words of one piece of news, behind the count of them (`news`).
const WORDS: usize = 256 - 1;

/// The bytes of `talk` with the name `name`.
fn told(talk: &Talk, name: &[u8]) -> Vec<u8> {
    let room = [const { Cell::new(0) }; WORDS];
    let mut out = Writer::new(&room, |_| None, |_| ());
    talk.write(&mut out, name);
    let words = out.end().expect("it fits");
    room[..words].iter().flat_map(|word| word.get().to_le_bytes()).collect()
}

/// It comes back as it was told, whoever speaks and whosever it is, and a part of it is none.
#[test]
fn a_talk_is_read_as_it_was_told() {
    let pilot = Talk { priority: 80, is_unqueued: true, slot: 0, key: 1 << 63 | 5, member: 0 };
    let aboard = Talk { priority: u32::MAX, is_unqueued: false, slot: 8, key: 7, member: u64::MAX };
    for (talk, name) in [(pilot, &b"Speak"[..]), (aboard, &[b'x'; LETTERS][..]), (Talk::default(), b"")] {
        let bytes = told(&talk, name);
        let mut from = Reader(&bytes);
        assert_eq!(from.word(), Some(CODE));
        assert_eq!(Talk::read(&mut from), Some((talk, name)));
        assert!(from.0.is_empty());
        for cut in (4..bytes.len()).step_by(4) {
            assert!(Talk::read(&mut Reader(&bytes[4..cut])).is_none(), "{cut} bytes of {}", bytes.len());
        }
    }
    assert!(go(Reader(&[])).is_none(), "nothing was told");
}
