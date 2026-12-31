//! WHERE A PLAYER'S SHIP IS AND HOW FAST, FOR ITS AUTOPILOT, GOES WITH IT when it crosses or is put once more. Nobody told it, and each PC
//! worked out from its own what the ship can fly and how far it takes to stop. The work is done in session/own_snap/solvers_of.h, which
//! has the measurements; here is what it says of it.
//! `sown_hb_put`: ships of players put with it, and `_sum`, a number of what was told: both the same on every PC. `_other`: of those,
//! ships that had something else here, this PC's own number, and what the fault was made of. `_left`: ships without an autopilot here,
//! and things their banks name that this PC has not.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, lockstep};

/// The counters: see the head.
const NAMES: [&str; 4] = ["sown_hb_put", "sown_hb_other", "sown_hb_left", "sown_hb_sum"];
/// The place of the sum in `NAMES`; what stands before it is added up.
const SUM: usize = 3;

static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// Another session begins.
pub(super) fn forget() {
    COUNTS.iter().for_each(|own| own.store(0, Relaxed));
}

/// `more` ships, others and left out ones were put, and `sum` is a number of what was told of them.
pub(super) fn put(more: [u64; SUM], sum: u64) {
    COUNTS.iter().zip(more).for_each(|(own, more)| {
        own.fetch_add(more, Relaxed);
    });
    COUNTS[SUM].store(lockstep::mix(COUNTS[SUM].load(Relaxed) ^ sum), Relaxed);
}

/// The counters now, as `NAMES` has them.
pub(super) fn all() -> [u64; NAMES.len()] {
    COUNTS.each_ref().map(|own| own.load(Relaxed))
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    NAMES.iter().zip(all()).for_each(|(name, own)| {
        row.u64(name, own);
    });
}

/// Behind a state that was taken in (session/own_snap/solvers_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown helm_banks_put(told: u32, other: u64, left: u64, sum: u64) =
            super::put([told.into(), other, left], sum)
    }
}
