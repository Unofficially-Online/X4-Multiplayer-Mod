//! The two rules against X4's own, written out as its machine code has them.
extern crate std;
use std::vec::Vec;

use super::*;

/// X4's comparison, with its order of sums.
fn x4_touches(block: &Block, place: [f32; 3], size: f32) -> bool {
    let from: [f32; 3] = core::array::from_fn(|i| place[i] - block[12 + i]);
    (0..3).all(|axis| {
        let row = 16 + 4 * axis;
        let along = from[1] * block[row + 1] + from[0] * block[row] + block[row + 2] * from[2];
        block[4 + axis] - block[axis] < along + size && along - size < block[axis] + block[4 + axis]
    })
}

/// A box of half size `half`, its middle beside its place, turned about the upright axis.
fn block(half: [f32; 3], middle: [f32; 3], place: [f32; 3], turn: f32) -> Block {
    let mut made = [0.0; FLOATS];
    made[..3].copy_from_slice(&half);
    made[4..7].copy_from_slice(&middle);
    made[12..15].copy_from_slice(&place);
    let (sine, cosine) = std::primitive::f32::sin_cos(turn);
    made[16..19].copy_from_slice(&[cosine, 0.0, sine]);
    made[20..23].copy_from_slice(&[0.0, 1.0, 0.0]);
    made[24..27].copy_from_slice(&[-sine, 0.0, cosine]);
    made
}

/// The next number of a small generator, 0 to 1.
fn next(word: &mut u64) -> f32 {
    *word = word.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    (*word >> 40) as f32 / 16_777_216.0
}

/// 200,000 made-up pairs, near the zone's middle and far out: what touches for X4 touches here; what passes here
/// passes for X4; and both answers do come.
#[test]
fn no_box_x4_would_touch_is_missed() {
    let mut word = 25;
    let mut seen = [0u32; 3];
    for round in 0..200_000 {
        let out = if round % 2 == 0 { 100.0 } else { 900_000.0 };
        let mut some = |by: f32| core::array::from_fn(|_| (next(&mut word) - 0.5) * by);
        let (half, middle, middle_of, beside): ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) =
            (some(400.0), some(60.0), some(out), some(500.0));
        let made = block(half.map(|side| side.max(-side)), middle, middle_of, next(&mut word) * 6.0);
        let place = core::array::from_fn(|i| middle_of[i] + beside[i]);
        let size = next(&mut word) * 80.0;
        let (x4, ours) = (x4_touches(&made, place, size), touches(&made, place, size));
        assert!(ours || !x4, "missed: {made:?} {place:?} {size}");
        seen[usize::from(x4) + usize::from(ours)] += 1;
    }
    assert!(seen[0] > 10_000 && seen[2] > 10_000, "{seen:?}");
    assert!(seen[1] < seen[2] / 4, "the slack takes too many: {seen:?}");
}

/// A place far outside is touched by nothing, one that is no number by everything.
#[test]
fn the_far_place_is_free_and_a_broken_one_is_not() {
    let made = block([5_000.0; 3], [0.0; 3], [1.0, 2.0, 3.0], 0.7);
    assert!(!touches(&made, [1e15; 3], 1e4) && !x4_touches(&made, [1e15; 3], 1e4));
    assert!(touches(&made, [f32::NAN; 3], 1.0));
}

/// X4's lines for the two gaps, as its machine code has them.
fn x4_take_out(list: &mut Vec<u32>, asker: Option<usize>, dock: Option<usize>) {
    let mut gap = dock;
    let mut length = list.len();
    if let Some(asker) = asker {
        let mut first = asker;
        if let Some(dock) = dock
            && dock < asker
        {
            gap = Some(asker);
            first = dock;
        }
        length -= 1;
        if gap == Some(length) {
            gap = Some(first);
        }
        list[first] = list[length];
        list.truncate(length);
    }
    if let Some(gap) = gap {
        length -= 1;
        list[gap] = list[length];
        list.truncate(length);
    }
}

/// Every pair of places in lists of two to six, and one or none of the two: the same entries in the same order.
#[test]
fn the_gaps_are_filled_as_x4_does() {
    for own in 2..7usize {
        let places = || core::iter::once(None).chain((0..own).map(Some));
        for asker in places() {
            for dock in places().filter(|dock| dock.is_none() || *dock != asker) {
                let mut x4: Vec<u32> = (0..own as u32).collect();
                let mut ours = x4.clone();
                x4_take_out(&mut x4, asker, dock);
                let left = take_out(own, [asker, dock], |gap, last| ours[gap] = ours[last]);
                ours.truncate(left);
                assert_eq!(ours, x4, "{own} {asker:?} {dock:?}");
                assert!([asker, dock].into_iter().flatten().all(|gone| !ours.contains(&(gone as u32))));
            }
        }
    }
}
