//! WHO THROWS WHEN SOMEBODY COMES NEAR PEOPLE (row 402): a witness, nothing in the game is changed.
//!
//! The random word everybody in a step throws from is laid anew in each step. In single steps it is unlike on two PCs: one of them
//! threw more. MEASURED (the word of every step, both logs): tunnel466b-0595t, 13 throws more in 1,331 and one in 5,916;
//! noise402b-0595t, 2, 4, 1 and 4 more in 5,335, 5,621, 6,749 and 8,111; PC 1 alone each time. In 1,331 that PC alone laid things
//! out, and there was one throw for each of some things and none for all others. It was not their moving parts nor their glow
//! (`noise_word`), not an effect (`present_rng`) and not the start of a sound.
//! READING: when somebody comes near a person, X4 begins to move that person, and notes when it looks at them next: now and a
//! little, and the little is thrown (0x6bd830), one throw a person. How near somebody is each PC works out for itself.
//! INFERENCE: that these are the throws. This is to show it, or that it is not so.
//!
//! In the PERF_NEXT row, each PC's own: `sown_yo_on` 1 it stands, 2 it could not be put in (nothing else comes of it);
//! `sown_yo_people`, people X4 began to move in a step; `sown_yo_common`, those of them who cost the word all share a number;
//! `sown_yo_step`, the step of the last of them, and `sown_yo_last`, who it was.
//! HOW TO READ IT (with `native_gate_rng_rows`): as many of `_common` more on one PC as it threw more in the steps that are unlike
//! between two rows: it is the people. None more in a row with such a step: it is somebody else.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, lockstep, tls};

use super::wake_spot::{in_step, key_of};
use crate::perf::sector_owner;

/// X4 notes when a person is looked at next: the person.
type Stamp = extern "C" fn(Address);

/// `mov [rsp + 0x10], rbx`: how it begins.
const HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x10];
/// Where it is.
static PLACE: Site = Site::new(0x006b_d830, HEAD, None, 0, SiteKind::Entry, 0);
/// The domain of the word a step begins with (core/gate/frame.h).
const STEPS: u64 = 0x4e41_5449_5645_4741;
/// A word is the common one if it comes in so many throws from the one the step began with.
const THROWS: usize = 256;

/// The one.
static DOORS: Doors<1> = Doors::untaken();
/// See the head of the file.
static PEOPLE: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static COMMON: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static STEP: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static LAST: AtomicU64 = AtomicU64::new(0);

/// X4's next word behind `word`.
const fn next(word: u64) -> u64 {
    word.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f).rotate_right(30)
}

/// `word` is the one all share in `step`, and not one somebody has for themselves.
fn is_common(step: u64, word: u64) -> bool {
    let first = lockstep::seed(STEPS, step, 0, 0, 0, 0);
    core::iter::successors(Some(first), |&word| Some(next(word))).take(THROWS).any(|one| one == word)
}

/// In X4's place: X4's own, and a look at the word before and behind it.
extern "C" fn on_stamp(person: Address) {
    let before = tls::random_word().filter(|_| in_step());
    if let Some(x4) = DOORS.x4::<Stamp>(0) {
        x4(person);
    }
    let Some(before) = before else { return };
    PEOPLE.fetch_add(1, Relaxed);
    if tls::random_word() != Some(before) && is_common(gate::tick(), before) {
        COMMON.fetch_add(1, Relaxed);
        STEP.store(gate::tick(), Relaxed);
        LAST.store(key_of(person.value()), Relaxed);
    }
}

/// Where, and what stands there.
fn doors() -> [Door; 1] {
    [Door { at: PLACE.rva, head: HEAD, ours: Code::of::<Stamp>(on_stamp) }]
}

/// At the start of a step, on the frame thread, in a game whose sectors have owners: it is ours, tried once a session.
pub(crate) fn step_begin() {
    if sector_owner::requested() {
        DOORS.take(&PLACE, doors);
    }
}

/// X4's function back, at the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    [&PEOPLE, &COMMON, &STEP, &LAST].into_iter().for_each(|count| count.store(0, Relaxed));
    DOORS.give_back(doors)
}

/// The part of the PERF_NEXT row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_yo_on", DOORS.state()).u64("sown_yo_people", PEOPLE.load(Relaxed));
    row.u64("sown_yo_common", COMMON.load(Relaxed)).u64("sown_yo_step", STEP.load(Relaxed));
    row.hex_u64("sown_yo_last", LAST.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of step 1,331 in tunnel466b-0595t: PC 2 threw nothing, PC 1 thirteen times.
    #[test]
    fn the_common_word_is_known_after_some_throws() {
        let [first, last] = [0x32c8_1b3a_94c5_c114, 0xc3ef_815b_9023_ded1];
        assert_eq!(lockstep::seed(STEPS, 1331, 0, 0, 0, 0), first);
        assert_eq!((0..13).fold(first, |word, _| next(word)), last);
        assert!(is_common(1331, first) && is_common(1331, last));
    }

    /// Somebody's own word is not the common one, nor is that of another step.
    #[test]
    fn a_word_of_ones_own_is_not_the_common_one() {
        assert!(!is_common(1331, lockstep::seed(0x5834_4c43_4c49_5053, 1331, 0x9_2dab, 0, 0, 0)));
        assert!(!is_common(1332, 0x32c8_1b3a_94c5_c114));
    }
}
