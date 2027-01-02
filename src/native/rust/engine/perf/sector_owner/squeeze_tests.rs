//! What goes in codes comes out as it was, and whatever is broken or strange is refused.
extern crate std;
use std::boxed::Box;
use std::vec::Vec;
use std::{format, vec};

use super::pack::{Heads, pack, unpack};
use super::squeeze::{CODED, PLAIN, Tables, opened, sent, squeeze};

/// What `pack` leaves of `bytes`.
fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut heads: Heads = [0; size_of::<Heads>() / size_of::<u32>()];
    let mut room = vec![0; bytes.len() + bytes.len() / 255 + 16];
    let length = pack(None, bytes, &mut heads, &mut room).expect("room for the worst");
    room.truncate(length);
    room
}

/// What `pack` left, as it goes.
fn goes(packed: &[u8], has_codes: bool) -> Vec<u8> {
    let mut from = [&[0xee][..], packed].concat();
    let mut out = vec![0xee; packed.len() + 99];
    sent(&mut from, &mut out, has_codes).expect("a mark has room").to_vec()
}

/// Tables with something of before in them.
fn tables() -> Box<Tables> {
    vec![0xffff; size_of::<Tables>() / size_of::<u16>()].into_boxed_slice().try_into().expect("so many")
}

/// A piece that came, as `pack` left it.
fn comes(from: &[u8], room: usize) -> Option<Vec<u8>> {
    opened(from, &mut tables(), &mut vec![0xee; room]).map(<[u8]>::to_vec)
}

/// `bytes` come out as they were, with codes and without; the bytes that went.
fn there_and_back(bytes: &[u8], what: &str) -> usize {
    let small = packed(bytes);
    let plain = goes(&small, false);
    assert_eq!(plain, [&[PLAIN][..], &small].concat(), "{what}");
    let went = goes(&small, true);
    assert!(went.len() <= small.len() + 1 && [PLAIN, CODED].contains(&went[0]), "{what}");
    for way in [&plain, &went] {
        let back = comes(way, small.len()).unwrap_or_else(|| panic!("{what}: it does not open"));
        assert!(back == small, "{what}");
        let mut out = vec![0; bytes.len()];
        assert_eq!(unpack(&[], &back, &mut out), Some(bytes.len()), "{what}");
        assert!(out == bytes, "{what}");
    }
    went.len()
}

/// Numbers without an order, the same ones every time.
fn words(mut word: u64) -> impl FnMut() -> u64 {
    move || {
        word ^= word << 13;
        word ^= word >> 7;
        word ^= word << 17;
        word
    }
}

/// Bytes that do not repeat.
fn wild(count: usize, seed: u64) -> Vec<u8> {
    let mut next = words(seed);
    (0..count).map(|_| (next() >> 24) as u8).collect()
}

/// A piece as a sector has it: so many objects, each with a key, where it is and how it flies, flags and a time.
fn sector(objects: usize, seed: u64) -> Vec<u8> {
    let mut next = words(seed);
    let keys: Vec<u64> = (0..objects).map(|_| next()).collect();
    let mut piece = wild(96, seed);
    for (kind, size) in [(10u32, 64u32), (17, 40), (9, 24)] {
        piece.extend([kind, objects as u32, size, 0].iter().flat_map(|own| own.to_le_bytes()));
        for (i, key) in keys.iter().enumerate() {
            let mut some = |most: f32| (next() % 65_536) as f32 / 65_536.0 * most - most / 2.0;
            piece.extend(key.to_le_bytes());
            match kind {
                10 => {
                    piece.extend(keys[i / 16 * 16].to_le_bytes());
                    for most in [40_000.0, 9_000.0, 40_000.0, 0.0, 1.0, 1.0, 1.0, 1.0] {
                        piece.extend(some(most).to_le_bytes());
                    }
                    piece.extend((1_234.5 + f64::from(some(600.0))).to_le_bytes());
                    piece.extend([(i % 3) as u32, 0].iter().flat_map(|own| own.to_le_bytes()));
                }
                17 => {
                    for most in [300.0, 90.0, 300.0, 0.0, 0.2, 0.2, 0.2, 0.0] {
                        piece.extend(some(most).to_le_bytes());
                    }
                }
                _ => {
                    for own in [3_400, 3_400, i as u32 % 5, 71] {
                        piece.extend(own.to_le_bytes());
                    }
                }
            }
        }
    }
    piece
}

/// Every length from nothing on, one byte alone, all alike, all there are in turn, noise, sectors, and parts of one.
#[test]
fn what_goes_in_codes_comes_out_as_it_was() {
    let noise = wild(70_000, 0x1234_5678_9abc_def1);
    let ships = sector(300, 77);
    for length in 0..=300 {
        there_and_back(&noise[..length], &format!("noise {length}"));
        there_and_back(&vec![7; length], &format!("alike {length}"));
        there_and_back(&ships[96..96 + length], &format!("ships {length}"));
        let turn: Vec<u8> = (0..length).map(|at| at as u8).collect();
        there_and_back(&turn, &format!("in turn {length}"));
        let few: Vec<u8> = noise[..length].iter().map(|own| own & 3).collect();
        there_and_back(&few, &format!("few {length}"));
    }
    for byte in 0..=u8::MAX {
        there_and_back(&[byte], "one alone");
        there_and_back(&[byte; 5_000], "one alone, often");
    }
    assert!(there_and_back(&noise, "noise") < noise.len() + 99);
    assert_eq!(
        there_and_back(&noise[..900], "little noise"),
        packed(&noise[..900]).len() + 1,
        "it goes as it is"
    );
    for (objects, seed) in [(1, 1), (2, 2), (9, 3), (40, 4), (128, 5), (129, 6), (700, 7), (3_000, 8)] {
        let piece = sector(objects, seed);
        let (went, small) = (there_and_back(&piece, &format!("{objects} objects")), packed(&piece).len());
        assert!(objects < 40 || went * 10 < small * 9, "{objects}: {went} of {small}");
    }
}

/// A count goes on at 15, and then at each 255 more: for the new bytes, and for those that come again.
#[test]
fn a_count_that_goes_on_comes_out_as_it_was() {
    for new in [14, 15, 16, 269, 270, 271, 524, 525, 526, 5_000] {
        for again in [4, 18, 19, 20, 273, 274, 275, 528, 529, 530, 9_000] {
            let head: Vec<u8> = wild(new, 99).iter().map(|own| own & 31).collect();
            let piece = [&head[..], &vec![9; again + 1], &head, &vec![9; again], b"end"].concat();
            there_and_back(&piece, &format!("{new} new, {again} again"));
        }
    }
}

/// Bytes whose shortest codes would be too long: each comes as often as the two next rarer ones together.
#[test]
fn no_code_is_too_long() {
    let (mut before, mut own, mut all) = (1usize, 1usize, Vec::new());
    for byte in 0..24u8 {
        // four at a time, one for each place
        all.extend(vec![byte.wrapping_mul(37); 4 * own]);
        (before, own) = (own, before + own);
    }
    // as `pack` tells new bytes alone
    let mut small = vec![0xf0];
    small.extend(vec![255; (all.len() - 15) / 255]);
    small.push(((all.len() - 15) % 255) as u8);
    small.extend(&all);
    let went = goes(&small, true);
    assert!(went[0] == CODED && went.len() * 3 < small.len(), "{} of {}", went.len(), small.len());
    assert!(comes(&went, small.len()).is_some_and(|back| back == small));
}

/// It is refused wherever it is cut, with more behind it, without room, and when any of its bytes is another.
#[test]
fn a_broken_one_is_refused() {
    let small = packed(&sector(40, 4));
    let went = goes(&small, true);
    assert_eq!(went[0], CODED);
    for cut in 0..went.len() {
        assert_eq!(comes(&went[..cut], small.len()), None, "cut at {cut}");
    }
    assert_eq!(comes(&[&went[..], &[0]].concat(), small.len()), None);
    assert_eq!(comes(&went, small.len() - 1), None);
    assert!(comes(&went, small.len() + 1).is_some());
    for at in 0..went.len() {
        for other in [1, 2, 0x10, 0x80, 0xff] {
            let mut broken = went.clone();
            broken[at] ^= other;
            // where one byte alone is of a kind, the other code beside its own means nothing
            assert!(comes(&broken, small.len()).is_none_or(|back| back == small), "{at} {other}");
        }
    }
}

/// Whatever comes: nothing is read or written outside, and it has an end.
#[test]
fn strange_ones_are_refused() {
    for strange in
        [&[][..], &[0], &[3], &[CODED], &[CODED, 0], &[CODED; 40], &[CODED, 0xff, 0xff, 0xff, 0xff, 0xff]]
    {
        assert_eq!(comes(strange, 1_000), None, "{strange:?}");
    }
    // so many bytes that nobody has room for them, and more than there are bits
    assert_eq!(comes(&[CODED, 0xff, 0xff, 0xff, 0x7f, 1, 2, 3, 4, 5, 6, 7, 8], 1_000), None);
    assert_eq!(comes(&[CODED, 0xff, 7, 1, 2, 3, 4, 5, 6, 7, 8], 2_000), None);
    let noise = wild(60_000, 3);
    let went = goes(&packed(&sector(128, 5)), true);
    for from in 0..20_000 {
        let strange = [&[CODED, 0xff, 1][..], &noise[from..from + from % 90]].concat();
        assert_eq!(comes(&strange, 300), None);
        // the codes are right, and what stands in them is not
        let at = 9 + from % (went.len() - 9);
        let strange = [&went[..at], &noise[from..from + went.len() - at]].concat();
        assert!(strange == went || comes(&strange, 20_000).is_none());
    }
}

/// What is no piece of `pack` has no codes, and is told as it is.
#[test]
fn only_what_pack_left_goes_in_codes() {
    let mut out = vec![0; 1_000];
    for strange in [&[][..], &[0x50; 100], &[0xf0; 100], &[0xff; 100], &[0x10, 1, 0xff, 0xff]] {
        assert_eq!(squeeze(strange, &mut out), None, "{strange:?}");
    }
    let small = packed(&sector(40, 4));
    assert_eq!(squeeze(&small, &mut []), None, "no room");
    assert!(squeeze(&small, &mut vec![0; small.len()]).is_some());
}

/// A PC of before and one of now: neither takes a piece of the other for one of its own.
#[test]
fn the_form_of_before_is_none_of_now() {
    let mut out = vec![0; 300_000];
    let noise = wild(3_000, 21);
    let pieces = (0..=40).map(|length| noise[..length].to_vec());
    let pieces = pieces.chain((0..=40).map(|length| vec![0; length])).chain([sector(128, 5), sector(700, 7)]);
    for piece in pieces {
        let small = packed(&piece);
        assert_eq!(comes(&small, 300_000), None, "{} of before", piece.len());
        for has_codes in [false, true] {
            assert_eq!(unpack(&[], &goes(&small, has_codes), &mut out), None, "{} of now", piece.len());
        }
    }
}
