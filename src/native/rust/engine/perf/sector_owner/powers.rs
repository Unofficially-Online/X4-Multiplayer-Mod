//! WHAT A SHIP CAN FLY IS WORKED OUT ONCE MORE WHEN ITS CROSSING IS DONE. X4 does it in the middle of a crossing, by a speed that is
//! each PC's own there: from then on, until the next time 8 to 10 s later, a ship had other accelerations or took another way to
//! stop on one PC, and flew apart. MEASURED: 98c00 in line-late-0511 at step 2,689, b4c3d in near10-long, near11-long and
//! test-goon-0510, player 1's ship 92dab in near11-meet at step 3,047 and near11-meet-2 at 2,203. So every PC has X4's own function
//! do it again behind all that, in the same step (session/own_snap/powers_of.h).
//! `sown_pw_done`: ships it was done for, `_sum`: a number of what came out, both the same on every PC. `_other`: of those, ships
//! that had something else before, and `_was`: a number of what they had. `_was` unlike on two PCs: this was needed. `_not`:
//! ships nothing steers, `_lost`: ships it could not be done for, which must be 0.
//! Not covered: what the pilots that begin in the crossing ask of it goes before this.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, lockstep};

use super::pieces;

/// The counters: see the head.
const NAMES: [&str; 6] =
    ["sown_pw_done", "sown_pw_sum", "sown_pw_other", "sown_pw_was", "sown_pw_not", "sown_pw_lost"];
/// The places in `NAMES`.
const DONE: usize = 0;
const SUM: usize = 1;
const OTHER: usize = 2;
const WAS: usize = 3;
const NOT: usize = 4;
const FAILED: usize = 5;

static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// Another session begins.
pub(super) fn forget() {
    COUNTS.iter().for_each(|own| own.store(0, Relaxed));
}

/// The live `ship` has crossed, and nothing waits for it any longer.
pub(super) fn crossed(ship: Address) {
    if let Some((what, sums)) = pieces::powers(ship) {
        note(what, sums);
    }
}

/// What came of one ship: see `pieces::Doors::powers`.
pub(super) fn note(what: i32, [was, is]: [u64; 2]) {
    let one = |at: usize| COUNTS[at].fetch_add(1, Relaxed);
    let mix = |at: usize, own: u64| COUNTS[at].store(lockstep::mix(COUNTS[at].load(Relaxed) ^ own), Relaxed);
    match what {
        0 | 1 => {
            one(DONE);
            mix(SUM, is);
            mix(WAS, was);
            if what == 1 {
                one(OTHER);
            }
        }
        -1 => {
            one(NOT);
        }
        _ => {
            one(FAILED);
        }
    }
}

/// The counters, for a test.
#[cfg(test)]
pub(super) fn all() -> [u64; NAMES.len()] {
    core::array::from_fn(|at| COUNTS[at].load(Relaxed))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, own) in NAMES.iter().zip(&COUNTS) {
        row.u64(name, own.load(Relaxed));
    }
}
