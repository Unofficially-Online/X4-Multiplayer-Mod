//! A ship's pilot hangs on the ship, not on how many ships of its job a PC has made.
use x4::{Address, Cell};

use super::fitted::DOMAIN;
use super::pictures::from_own;

/// The job's word at the start, a number made of its name, and the thread's words for two ships.
const JOB: u64 = 0xcbf2_9ce4_8422_2325;
const SHIP: u64 = 0x0005_3200_0000_0a1d;
const NEXT: u64 = 0x0005_3200_0000_0a1e;

/// X4 throws from the word at `at`, which goes on.
fn thrown(at: Address) -> u64 {
    let word = at.load_plain::<u64>().wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
    at.store_plain::<u64>(word.rotate_right(13));
    at.load_plain::<u64>()
}

/// What X4 looks up for a ship, and whom it puts aboard.
fn fitted(thread: u64, kept: &Cell<u64>) -> [u64; 2] {
    [1, 2].map(|which| from_own([DOMAIN, which], thread, Address::new(kept.as_ptr() as usize), thrown))
}

/// docks17-start2, step 2,589: one PC had made ships of these jobs for 1,700 steps, the other none. Behind the opening both make
/// the same ship, and it has to have the same pilot.
#[test]
fn a_pilot_hangs_on_no_ship_another_pc_lacks() {
    let [one, other] = [Cell::new(JOB), Cell::new(JOB)];
    (1..=48).for_each(|own| _ = fitted(NEXT + own, &one));
    assert_eq!((one.get(), other.get()), (JOB, JOB));
    assert_eq!(fitted(SHIP, &one), fitted(SHIP, &other));
    // The next ship has another, and what it carries does not hang on what was looked up.
    assert_ne!(fitted(SHIP, &one), fitted(NEXT, &one));
    let [choice, fit] = fitted(SHIP, &one);
    assert_ne!(choice, fit);
}

/// Without owners the job's own word goes on, as X4 has it: the row of pilots both PCs gave out in that game, one after the other.
#[test]
fn without_owners_the_jobs_word_goes_on() {
    let [one, other] = [Cell::new(JOB), Cell::new(JOB)];
    let first = fitted(0, &one);
    assert_ne!(one.get(), JOB);
    assert_ne!(fitted(0, &one), first);
    // Whoever comes later begins where the first began: the fault.
    assert_eq!(fitted(0, &other), first);
}
