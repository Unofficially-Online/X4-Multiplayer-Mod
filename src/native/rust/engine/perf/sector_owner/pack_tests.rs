//! What is packed comes out as it was, and a broken one is refused.
extern crate std;
use std::vec::Vec;
use std::{format, vec};

use super::pack::{Base, BaseHeads, Heads, index, pack, unpack};

/// `bytes` packed.
fn packed(bytes: &[u8]) -> Vec<u8> {
    packed_behind(&[], bytes)
}

/// `bytes` packed behind `base`.
fn packed_behind(base: &[u8], bytes: &[u8]) -> Vec<u8> {
    let mut heads: Heads = [7; size_of::<Heads>() / size_of::<u32>()];
    let mut own: BaseHeads = [0; size_of::<BaseHeads>() / size_of::<u32>()];
    // in two portions, as it comes in parts
    let half = base.len() / 2;
    index(&base[..half], 0, &mut own);
    index(base, half, &mut own);
    let base = (!base.is_empty()).then_some(Base { bytes: base, heads: &own });
    let mut room = vec![0; bytes.len() + bytes.len() / 255 + 16];
    let length = pack(base, bytes, &mut heads, &mut room).expect("room for the worst");
    room.truncate(length);
    room
}

/// Bytes that do not repeat.
fn wild(count: usize) -> Vec<u8> {
    let mut word = 0x1234_5678_9abc_def1_u64;
    let next = |_| {
        word ^= word << 13;
        word ^= word >> 7;
        word ^= word << 17;
        word as u8
    };
    (0..count).map(next).collect()
}

/// Nothing, little, all alike, wild ones, ships with one number apart, and each length a count goes on at.
#[test]
fn what_is_packed_comes_out_as_it_was() {
    let mut all = vec![vec![], vec![1], vec![1, 2, 3, 4], vec![0; 100_000], wild(70_000)];
    let ship = wild(200);
    all.push((0..900u32).flat_map(|i| [&ship[..], &i.to_le_bytes()].concat()).collect());
    for new in [14, 15, 16, 269, 270, 271, 525] {
        for again in [4, 18, 19, 20, 273, 274, 275, 529] {
            let head = wild(new);
            all.push([&head[..], &vec![9; again + 1], &head[..new.min(again)], b"end"].concat());
        }
    }
    all.push([wild(65_535), wild(65_535), wild(65_536), wild(65_536), wild(65_537)].concat());
    for (i, bytes) in all.iter().enumerate() {
        let small = packed(bytes);
        let mut out = vec![0; bytes.len()];
        assert_eq!(unpack(&[], &small, &mut out), Some(bytes.len()), "{i}");
        assert!(out == *bytes, "{i}");
        if let Some(short) = bytes.len().checked_sub(1) {
            assert_eq!(unpack(&[], &small, &mut out[..short]), None, "{i}");
        }
    }
    let ships = &all[5];
    assert!(packed(ships).len() * 10 < ships.len(), "{}", packed(ships).len());
}

/// One that is cut, or goes back to before its beginning, is none; whatever comes, nothing is written outside the room.
#[test]
fn a_broken_one_is_refused() {
    let bytes = [&wild(40)[..], &[5; 300], &wild(40)].concat();
    let small = packed(&bytes);
    let mut out = vec![0; 1000];
    for cut in 0..small.len() {
        assert_ne!(unpack(&[], &small[..cut], &mut out), Some(bytes.len()), "{cut}");
    }
    let far = &[0x10, 1, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0][..];
    for broken in [&[][..], &[0x10], &[0x10, 1, 0, 0], &[0x10, 1, 2, 0], &[0xf0, 255], &[0x0f, 1, 0], far] {
        assert_eq!(unpack(&[], broken, &mut out), None, "{}", format!("{broken:?}"));
    }
    // five bytes back with one written: four of a base, but not when it has three, and not from there on into the piece
    assert_eq!(unpack(&[9, 8, 7, 6], &[0x10, 1, 5, 0], &mut out), Some(5));
    assert_eq!(out[..5], [1, 9, 8, 7, 6]);
    assert_eq!(unpack(&[8, 7, 6], &[0x10, 1, 5, 0], &mut out), None);
    assert_eq!(unpack(&[9, 8, 7, 6], &[0x11, 1, 5, 0], &mut out), None);
    let mut noise = wild(6_000);
    for from in 0..5_000 {
        noise[from] &= 0x7f;
        let _any = unpack(&[], &noise[from..from + 1_000], &mut out);
        let _any = unpack(&noise[..300], &noise[from..from + 1_000], &mut out);
    }
}

/// Without room nothing is told as whole.
#[test]
fn too_little_room_is_told() {
    let bytes = wild(500);
    let small = packed(&bytes);
    let mut heads: Heads = [0; size_of::<Heads>() / size_of::<u32>()];
    for room in [0, 1, 100, small.len() - 1] {
        assert_eq!(pack(None, &bytes, &mut heads, &mut vec![0; room]), None, "{room}");
    }
}

/// A sector told twice: a thousand objects of which nothing repeats, and each has moved between the two.
#[test]
fn behind_what_both_have_only_what_is_otherwise_goes() {
    let first = wild(200_000);
    let mut then = first.clone();
    then.chunks_mut(200)
        .enumerate()
        .for_each(|(i, object)| object[..8].copy_from_slice(&(i as u64).to_le_bytes()));
    // one of them is gone, and one is new
    then.drain(100_000..100_200);
    then.splice(50_000..50_000, wild(230).into_iter().rev());
    let small = packed_behind(&first, &then);
    assert!(packed(&then).len() > 190_000 && small.len() < 14_000, "{}", small.len());
    let mut out = vec![0; then.len()];
    assert_eq!(unpack(&first, &small, &mut out), Some(then.len()));
    assert!(out == then);
    // behind anything else it is none, or not that
    let other = &first[..first.len() - 1];
    assert!(unpack(other, &small, &mut out) != Some(then.len()) || out != then);
}

/// Whatever stands before it, and wherever it is cut into parts.
#[test]
fn behind_any_base_it_comes_out_as_it_was() {
    let ship = wild(100);
    let base: Vec<u8> = (0..300u32).flat_map(|i| [&ship[..], &i.to_le_bytes()].concat()).collect();
    let turned = [&base[7_000..], &ship[..50], &base[..9_000], b"end"].concat();
    for piece in [&base[..], &turned, &turned[3..], &base[base.len() - 9..], &[], &[0; 3], &wild(5_000)] {
        for cut in [1, 1_000, usize::MAX] {
            for part in piece.chunks(cut.max(piece.len() / 50)) {
                let small = packed_behind(&base, part);
                let mut out = vec![0; part.len()];
                assert_eq!(unpack(&base, &small, &mut out), Some(part.len()));
                assert!(out == part);
            }
        }
    }
    assert!(packed_behind(&base, &base).len() < 200);
}
