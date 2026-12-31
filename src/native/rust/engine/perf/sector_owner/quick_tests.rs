//! A few things told in front of their sector's turn: which go together, and what their piece is read as.
extern crate std;

use std::{string::String, vec, vec::Vec};

use x4::Row;

use super::quick::{Absent, KEYS, PARTS, Rest, WHO, by_sector, parts, takes};

/// A thing's sector is its number's hundreds; below that it is in none.
fn sector_of(key: u64) -> u64 {
    key / 100 * 100
}

/// `keys`, and none behind them.
fn keys(keys: &[u64]) -> [u64; KEYS] {
    core::array::from_fn(|at| keys.get(at).copied().unwrap_or(0))
}

/// One piece for each sector, in the order they are named, with its things in theirs; who is in none is in no piece.
#[test]
fn each_sector_has_a_piece() {
    let mut all = Vec::new();
    by_sector(&keys(&[301, 0, 102, 7, 303, 105]), sector_of, |sector, own| all.push((sector, own)));
    assert_eq!(all, [(300, keys(&[301, 303])), (100, keys(&[102, 105]))]);
    by_sector(&keys(&[]), sector_of, |sector, _| panic!("{sector}"));
}

/// The largest list goes in one.
#[test]
fn all_may_be_in_one() {
    let all: Vec<u64> = (201..).take(KEYS).collect();
    let mut count = 0;
    by_sector(&keys(&all), sector_of, |sector, own| {
        assert_eq!((sector, own), (200, keys(&all)));
        count += 1;
    });
    assert_eq!(count, 1);
}

/// What is left out, the bytes for `quick.h`, and nothing told of any ship (`told::Parts`). One byte less is none.
#[test]
fn a_piece_is_read_as_it_was_written() {
    let piece = |left: u32| {
        let mut piece = Vec::new();
        for word in [left, 3] {
            piece.extend(word.to_le_bytes());
        }
        piece.extend([5, 6, 7]);
        piece.extend(vec![0; 7 * 4]);
        piece
    };
    let own = piece(0);
    let (is_whole, state, told) = parts(&own).expect("whole");
    assert!(is_whole && state == [5, 6, 7] && told.iter().all(|own| own.is_empty()));
    assert!(!parts(&piece(1)).expect("whole").0);
    assert!((0..own.len()).all(|bytes| parts(&own[..bytes]).is_none()));
}

/// The owner has what it told, and behind the hand-over so has everybody: a piece from before would set its things back.
#[test]
fn who_takes_a_piece_in() {
    assert!(takes(false, false));
    assert!([(true, false), (false, true), (true, true)].iter().all(|&(own, over)| !takes(own, over)));
}

/// Each first thing once, with its first step, its pieces and what they lacked together; no thing (0) and who comes when all
/// places are taken are not named.
#[test]
fn what_was_absent_is_named_once() {
    let shown = |own: &Absent| {
        let mut out = [0; 1024];
        let mut row = Row::begin(&mut out);
        own.show(&mut row, "who");
        let length = row.len();
        String::from_utf8(out[..length].to_vec()).unwrap()
    };
    let own = Absent::new();
    assert!(shown(&own).ends_with("who="));
    for (key, things, tick) in [(0x7f, 4, 800), (0, 0, 801), (0x8000_0000_0000_0012, 1, 900), (0x7f, 3, 1000)]
    {
        own.add(key, things, tick);
    }
    assert!(shown(&own).ends_with("who=800:7f:2:7+900:8000000000000012:1:1"));
    (1..=WHO as u64).for_each(|key| own.add(key << 32, 1, key));
    assert_eq!(shown(&own).matches('+').count(), WHO - 1);
}

/// Each part once, with its pieces, its things and its first step, and why the first thing did not take it, in one word of the
/// row; a text without parts names nothing, and who comes when all places are taken is not named.
#[test]
fn what_was_not_taken_is_named_by_its_part() {
    let shown = |own: &Rest| {
        let mut out = [0; 4096];
        let mut row = Row::begin(&mut out);
        own.show(&mut row);
        let length = row.len();
        String::from_utf8(out[..length].to_vec()).unwrap()
    };
    let own = Rest::new();
    own.add(b"", 7);
    assert!(shown(&own).ends_with("sown_qk_rest= sown_qk_rest_first="));
    own.add(b"route_unmapped:2 first=(route side=session why=unmapped) none=80", 800);
    own.add(b"pose_shape:1,route_unmapped:30 first=(pose why=far)", 900);
    let text = shown(&own);
    assert!(text.contains("sown_qk_rest=route_unmapped:2:32:800+pose_shape:1:1:900 "), "{text}");
    let first = "sown_qk_rest_first=(route_side=session_why=unmapped)_none=80+(pose_why=far)";
    assert!(text.ends_with(first), "{text}");
    for name in ["a", "b", "c", "d", "e", "f"] {
        own.add(std::format!("{name}:1").as_bytes(), 1);
    }
    let text = shown(&own);
    let names = text.split(' ').find(|own| own.starts_with("sown_qk_rest=")).unwrap();
    assert_eq!(names.matches('+').count(), PARTS - 1);
    own.forget();
    assert!(shown(&own).ends_with("sown_qk_rest= sown_qk_rest_first="));
}
