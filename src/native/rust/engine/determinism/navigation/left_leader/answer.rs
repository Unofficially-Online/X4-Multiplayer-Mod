//! The place and speed a follower is put back with, and what is counted of it (the frame thread, inside X4's work on
//! the waiting orders).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::lockstep::mix;
use x4::{Address, Row, float, gate, image, math};

use super::kept::{self, Kept, put_on, speed_on};
use super::{FRAME, ON, in_step};
use crate::determinism::creation::world_identity;
use crate::determinism::navigation::path_transforms::{IDENTITY, Matrix, STANDS, Speed, carried_by};

/// X4's question: the object, where its place and its speed go, the space, and two flags.
pub(super) type FrameOf = extern "C" fn(usize, usize, usize, usize, u8, u8);

/// A place and a speed.
type Moving = (Matrix, Speed);

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: followers put back in a session; those whose leader left their space, those who had gone along with it,
/// those whose leader left a third space; leaders nobody kept (X4's own answer); answers of X4's that were not ours;
/// questions outside a session (X4's own answer).
const COUNT_NAMES: [&str; 7] =
    ["ll_asked", "ll_left", "ll_along", "ll_apart", "ll_untold", "ll_unlike", "ll_other"];
/// Followers put back.
const ASKED: usize = 0;
/// The leader's old space is the follower's.
const LEFT: usize = 1;
/// The leader's new space is.
const ALONG: usize = 2;
/// Neither is.
const APART: usize = 3;
/// Nobody kept the leader.
const UNTOLD: usize = 4;
/// X4's own answer was another.
const UNLIKE: usize = 5;
/// Questions outside a session.
const OTHER: usize = 6;
/// The sum of all answers, each with its step and its leader: the same on every client.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The same of X4's own answers: with the same `ll_asked`, another number on another client is the fault itself.
static X4_SUM: AtomicU64 = AtomicU64::new(0);

/// How many of the `UNLIKE` ones the row names.
const NAMED: usize = 4;
/// Of one: the step, the leader's key, how far the two places are apart in cm and the two speeds in cm/s.
const WORDS: usize = 4;
/// The last ones, the newest at `(UNLIKE's count - 1) % NAMED`.
static LAST: [[AtomicU64; WORDS]; NAMED] = [const { [const { AtomicU64::new(0) }; WORDS] }; NAMED];

/// The most parents looked at between what a ship refers to and the ship that left.
const PARENTS: u32 = 16;

/// One more of `count`; how many there were.
fn bump(count: usize) -> u64 {
    COUNTS[count].fetch_add(1, Relaxed)
}

/// An object's runtime ID.
fn id_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The leaver that `object` is, or is a part of, and that ship; None: nobody kept one.
fn leaver_of(object: Address) -> Option<(Address, Kept)> {
    let mut at = object;
    for _ in 0..PARENTS {
        if at.is_null() {
            break;
        }
        if let Some(kept) = kept::find(id_of(at)) {
            return Some((at, kept));
        }
        at = at.offset(component::PARENT.offset).load_plain::<Address>();
    }
    None
}

/// `object`'s place and speed in `space` when its ship left, and which count that is; None: nobody can tell.
fn ours(object: Address, space: Address) -> Option<(Moving, usize)> {
    let (ship, then) = leaver_of(object)?;
    let to = id_of(space);
    let (place, speed, kind) = if then.space == to {
        (then.place, then.speed, LEFT)
    } else if let Some(now) = kept::now(then.id).filter(|now| now.space == to) {
        (now.place, now.speed, ALONG)
    } else {
        let (mut place, mut speed) = (then.place, then.speed);
        let from = x4::registry::find(then.space)?.address();
        carried_by(from, space, &mut place, &mut speed).then_some((place, speed, APART))?
    };
    if ship == object {
        return Some(((place, speed), kind));
    }
    let (mut part, mut moves) = (IDENTITY, STANDS);
    carried_by(object, ship, &mut part, &mut moves)
        .then(|| ((put_on(&part, &place), speed_on(&moves, &place, &speed)), kind))
}

/// The two answers are the same but for the fourth floats, which nobody reads.
fn same(a: &Moving, b: &Moving) -> bool {
    let whole = |i: &usize| i % 4 != 3;
    (0..16).filter(whole).all(|i| a.0[i] == b.0[i]) && (0..8).filter(whole).all(|i| a.1[i] == b.1[i])
}

/// How far two points or speeds are apart, in whole hundredths.
fn apart(a: &[f32], b: &[f32]) -> u64 {
    let square =
        a.iter().zip(b).take(3).map(|(&a, &b)| f64::from(a) - f64::from(b)).map(|d| d * d).sum::<f64>();
    float::to_u64_c(math::sqrt(square) * 100.0)
}

/// What one answer adds to a sum in step `tick`.
fn told(tick: u64, leader: u64, (place, speed): &Moving) -> u64 {
    let floats = place.iter().chain(speed).enumerate().filter(|(i, _)| i % 4 != 3);
    floats.fold(mix(tick) ^ leader, |word, (_, value)| mix(word ^ u64::from(value.to_bits())))
}

/// In the place of X4's question for the place and speed of a reference that is taken away.
pub(super) extern "C" fn left_place(
    object: usize,
    place: usize,
    speed: usize,
    space: usize,
    whole: u8,
    motion: u8,
) {
    let Some(own) = image::address(FRAME).as_c_fn::<FrameOf>() else { return };
    own(object, place, speed, space, whole, motion);
    if !in_step() {
        bump(OTHER);
        return;
    }
    let (place, speed) = (Address::new(place), Address::new(speed));
    let x4s = (place.load_plain::<Matrix>(), speed.load_plain::<Speed>());
    let leader = world_identity::portable_key(id_of(Address::new(object)));
    let ours = ours(Address::new(object), Address::new(space));
    if let Some((answer, _)) = &ours
        && super::mode() == ON
    {
        place.store_plain::<Matrix>(answer.0);
        speed.store_plain::<Speed>(answer.1);
    }
    count(gate::tick(), leader, &x4s, ours);
}

/// The counters and the sums for one follower.
fn count(tick: u64, leader: u64, x4s: &Moving, ours: Option<(Moving, usize)>) {
    bump(ASKED);
    X4_SUM.fetch_add(told(tick, leader, x4s), Relaxed);
    let Some((answer, kind)) = ours else {
        bump(UNTOLD);
        SUM.fetch_add(mix(mix(tick) ^ leader), Relaxed); // X4's answer may be this PC's own
        return;
    };
    bump(kind);
    SUM.fetch_add(told(tick, leader, &answer), Relaxed);
    if same(x4s, &answer) {
        return;
    }
    let n = bump(UNLIKE) as usize;
    let words = [tick, leader, apart(&x4s.0, &answer.0), apart(&x4s.1, &answer.1)];
    LAST[n % NAMED].iter().zip(words).for_each(|(place, word)| place.store(word, Relaxed));
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    COUNTS.iter().chain(LAST.iter().flatten()).for_each(|word| word.store(0, Relaxed));
    SUM.store(0, Relaxed);
    X4_SUM.store(0, Relaxed);
}

/// The status row's fields; `ll_last`: the last of `ll_unlike`, `step:leader:cm apart/cm/s apart`. All but `ll_unlike`,
/// `ll_x4sum` and `ll_last` are the same on every client.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("ll_sum", SUM.load(Relaxed)).hex64("ll_x4sum", X4_SUM.load(Relaxed)).key("ll_last");
    let mut none = true;
    for [tick, leader, place, speed] in LAST.each_ref().map(|one| one.each_ref().map(|w| w.load(Relaxed))) {
        if tick == 0 {
            continue;
        }
        if !none {
            row.append_text(",");
        }
        none = false;
        row.append_u64(tick).append_text(":").append_hex_u64(leader);
        row.append_text(":").append_u64(place).append_text("/").append_u64(speed);
    }
    if none {
        row.append_text("-");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At `x`, flying ahead with `z`.
    fn moving(x: f32, z: f32) -> Moving {
        let mut place = IDENTITY;
        place[0] = x;
        (place, [0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 0.0])
    }

    /// An answer's word hangs on its step, its leader, the place and the speed, and on no float that nobody reads.
    #[test]
    fn an_answer_has_its_own_word() {
        let word = told(3085, 7, &moving(1.0, 2.0));
        let mut fourth = moving(1.0, 2.0);
        (fourth.0[3], fourth.0[15], fourth.1[7]) = (5.0, 6.0, 7.0);
        assert_eq!(word, told(3085, 7, &fourth));
        assert!(same(&moving(1.0, 2.0), &fourth));
        for (tick, leader, other) in [
            (3086, 7, moving(1.0, 2.0)),
            (3085, 8, moving(1.0, 2.0)),
            (3085, 7, moving(1.5, 2.0)),
            (3085, 7, moving(1.0, 2.5)),
        ] {
            assert_ne!(word, told(tick, leader, &other));
        }
        assert!(!same(&moving(1.0, 2.0), &moving(1.0, 2.5)) && !same(&moving(1.0, 2.0), &moving(1.5, 2.0)));
    }

    /// The row's distances are whole hundredths.
    #[test]
    fn a_distance_in_whole_centimetres() {
        assert_eq!(apart(&[4.0, 0.0, 1.0, 9.0], &[1.0, 0.0, 5.0, 0.0]), 500);
        assert_eq!(apart(&moving(29.0, 0.0).0, &moving(0.0, 0.0).0), 2900);
    }
}
