//! What the pictures of one zone throw hangs on no other zone.
extern crate std;

use std::vec::Vec;

use x4::data::random::proposed::{PCG_INCREMENT, PCG_MULTIPLIER, STEP_ROTATE_BITS};
use x4::{Address, Cell};

use super::pictures::{Pass, drawn};

/// The word of the step in which both PCs switch a zone on.
const STEP: u64 = 0x0594_d02d_6b86_1a75;
/// That zone: it lies in nobody's sector.
const SHARED: u64 = 0xaaf;

/// One throw of X4's from the word in `word`.
fn throw(word: &Cell<u64>) -> u64 {
    let next =
        word.get().wrapping_mul(PCG_MULTIPLIER).wrapping_add(PCG_INCREMENT).rotate_right(STEP_ROTATE_BITS);
    word.set(next);
    next
}

/// One pass of a PC over `zones`, each with its throws, behind a step whose word is `step`. What `SHARED` threw, and how often
/// all did.
fn passed(step: u64, zones: &[(u64, u32)]) -> (Vec<u64>, u64) {
    let (pass, word) = (Pass::new(), Cell::new(STEP));
    let at = Address::new(word.as_ptr() as usize);
    pass.next(step, 0);
    let mut shared = Vec::new();
    for &(zone, throws) in zones {
        pass.begins(at, zone, zone == SHARED);
        let thrown: Vec<u64> = (0..throws).map(|_| throw(&word)).collect();
        if zone == SHARED {
            shared = thrown;
        }
    }
    (shared, pass.next(0, word.get()))
}

/// hl10-near, step 5,236: one PC has more traffic than the other in front of the zone both have, and it throws there.
#[test]
fn a_zone_throws_the_same_whatever_was_before_it() {
    let (one, all) = passed(STEP, &[(0x9f6, 31), (0x9f3, 0), (SHARED, 12)]);
    let (other, few) = passed(STEP, &[(SHARED, 12), (0x9f2, 5)]);
    assert_eq!((one.len(), all, few), (12, 43, 17));
    assert_eq!(one, other);
    // As X4 does it, all from the step's word, it does not.
    assert_ne!(passed(0, &[(0x9f6, 31), (SHARED, 12)]).0, passed(0, &[(SHARED, 12)]).0);
}

/// Two zones, or one in two steps, do not throw the same.
#[test]
fn no_two_zones_throw_the_same() {
    let first = passed(STEP, &[(SHARED, 12)]).0;
    assert_ne!(first, passed(STEP + 1, &[(SHARED, 12)]).0);
    let word = Cell::new(STEP);
    let pass = Pass::new();
    pass.next(STEP, 0);
    let mut begun: Vec<u64> = (0..50)
        .map(|zone| {
            pass.begins(Address::new(word.as_ptr() as usize), zone, true);
            word.get()
        })
        .collect();
    begun.sort_unstable();
    begun.dedup();
    assert_eq!(begun.len(), 50);
}

/// Without owners the word is as the gate laid it, and the gate counts the throws itself; so it does where the zones had none.
#[test]
fn a_pass_without_a_word_is_left_alone() {
    let (pass, word) = (Pass::new(), Cell::new(STEP));
    let at = Address::new(word.as_ptr() as usize);
    pass.begins(at, SHARED, true);
    assert_eq!((word.get(), pass.next(STEP, STEP)), (STEP, u64::MAX));
    assert_eq!(pass.next(STEP, STEP), u64::MAX);
    pass.begins(Address::NULL, SHARED, true);
    pass.begins(at, SHARED, true);
    assert_ne!(word.get(), STEP);
    assert_eq!(pass.next(STEP, word.get()), 0);
    // Whoever has written into the word meanwhile: how often was thrown is not known.
    pass.begins(at, SHARED, true);
    assert_eq!(pass.next(STEP, 1), u64::MAX);
}

/// near15-shot, step 2,020: a job had made pictures beside one PC's player alone, and its word had gone on there. Behind the
/// opening of a zone both PCs pick the same job for the same place, and have to make the same ship of it.
#[test]
fn a_model_hangs_on_no_picture_another_pc_lacks() {
    let model = |thread: u64, kept: &Cell<u64>| {
        drawn(thread, Address::new(kept.as_ptr() as usize), |at| {
            let word = at.load_plain::<u64>().wrapping_mul(PCG_MULTIPLIER).wrapping_add(PCG_INCREMENT);
            at.store_plain::<u64>(word.rotate_right(STEP_ROTATE_BITS));
            at.load_plain::<u64>()
        })
    };
    let [one, other] = [Cell::new(STEP), Cell::new(STEP)];
    // One PC has five pictures of that job in the sector of its own player.
    (1..=5).for_each(|own| _ = model(SHARED + own, &one));
    assert_eq!(one.get(), other.get());
    assert_eq!(model(SHARED, &one), model(SHARED, &other));
    assert_eq!((one.get(), other.get()), (STEP, STEP));
    // The next one is another.
    assert_ne!(model(SHARED, &one), model(SHARED + 1, &one));
    // Without owners the job's own word goes on, as X4 has it.
    let first = model(0, &one);
    assert_eq!((first, one.get() == STEP), (one.get(), false));
    assert_ne!(model(0, &one), first);
}
