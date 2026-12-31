//! A LARGE SHIP IS PARKED ON EVERY PC WHERE ITS OWNER HAS IT when its sector opens or it crosses. A script ties such a ship to a
//! trading place and cuts that again, on the owner's PC alone, and the first thing a pilot does who begins anew is to leave when
//! his ship is parked. The work is done in session/own_snap/parks_of.h, which has the measurements; here is how often it was
//! needed.
//! AND IT IS IN WHAT IS LOOKED AT when a sector is handed over (`equal`): it opens when every PC has the same ships parked at
//! the same places, and one that is parked otherwise is put once more. `sown_prk_looked`: how many parked ships those looks
//! read, THE SAME ON EVERY PC. The others are each PC's own numbers. `sown_prk_told`: ties that were told here, and between two
//! large ships each of them tells it. `sown_prk_tied` and `sown_prk_cut`: those that were not here and are now, and those that
//! went; above 0 says that this was needed. `sown_prk_not`: ties that were told and are not here all the same. THE GOAL IS 0.
//! `.._last`: the step, the ship, where it is parked at its owner (0: nowhere), and for `sown_prk_cut_last` where it was here
//! before that.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate};

use super::events::count;
use super::lasts::Lasts;

/// Parked ships in all readings of this PC, those for the log of a test, too.
static READ: AtomicU64 = AtomicU64::new(0);
/// And in the looks at a sector that is handed over, the same on every PC.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Ships that came here as parked.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those of them that were not here before,
static TIED: AtomicU64 = AtomicU64::new(0);
/// and the last ones.
static LAST_TIED: Lasts<3, 3> = Lasts::new();
/// Ties that went, for the ship is parked elsewhere or nowhere,
static CUT: AtomicU64 = AtomicU64::new(0);
/// and the last ones.
static LAST_CUT: Lasts<4, 3> = Lasts::new();
/// Ships that are not parked as told,
static NOT: AtomicU64 = AtomicU64::new(0);
/// and the last ones.
static LAST_NOT: Lasts<3, 3> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&LOOKED, &TOLD, &TIED, &CUT, &NOT].into_iter().for_each(|own| own.store(0, Relaxed));
    [&LAST_TIED, &LAST_NOT].into_iter().for_each(Lasts::clear);
    LAST_CUT.clear();
}

/// See `READ`.
pub(super) fn read() -> u64 {
    READ.load(Relaxed)
}

/// A look read `ships` that are parked.
pub(super) fn looked(ships: u64) {
    LOOKED.fetch_add(ships, Relaxed);
}

/// In `step`: the ship `key` was parked at `was` here and is parked at `at` at its owner, so its tie went.
pub(super) fn cut(step: u64, key: u64, was: u64, at: u64) {
    count(&CUT);
    LAST_CUT.add([step, key, at, was]);
}

/// In `step`: the ship `key` came as parked at `at`; `was_other`: it was not here, `is_so`: it is now.
pub(super) fn told(step: u64, key: u64, at: u64, was_other: bool, is_so: bool) {
    count(&TOLD);
    if !is_so {
        count(&NOT);
        LAST_NOT.add([step, key, at]);
    } else if was_other {
        count(&TIED);
        LAST_TIED.add([step, key, at]);
    }
}

/// The counters `looked`, `told`, `tied`, `cut` and `not`, for a test.
#[cfg(test)]
pub(super) fn all() -> [u64; 5] {
    [&LOOKED, &TOLD, &TIED, &CUT, &NOT].map(|own| own.load(Relaxed))
}

/// The last ship of each kind, for a test.
#[cfg(test)]
pub(super) fn last() -> (Option<[u64; 3]>, Option<[u64; 4]>, Option<[u64; 3]>) {
    (LAST_TIED.all().last(), LAST_CUT.all().last(), LAST_NOT.all().last())
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_prk_looked", LOOKED.load(Relaxed));
    row.u64("sown_prk_told", TOLD.load(Relaxed)).u64("sown_prk_tied", TIED.load(Relaxed));
    LAST_TIED.field(row, "sown_prk_tied_last");
    row.u64("sown_prk_cut", CUT.load(Relaxed));
    LAST_CUT.field(row, "sown_prk_cut_last");
    row.u64("sown_prk_not", NOT.load(Relaxed));
    LAST_NOT.field(row, "sown_prk_not_last");
}

/// For each large ship that is told.
mod to_c {
    use super::gate;

    x4::c_api_function! {
        [] x4sown parks_read(ships: u64) = {
            super::READ.fetch_add(ships, super::Relaxed);
        }
    }
    x4::c_api_function! {
        [] x4sown parks_cut(key: u64, was: u64, at: u64) = super::cut(gate::tick(), key, was, at)
    }
    x4::c_api_function! {
        [] x4sown parks_told(key: u64, at: u64, was_other: i32, is_so: i32) = {
            super::told(gate::tick(), key, at, was_other != 0, is_so != 0);
        }
    }
}
