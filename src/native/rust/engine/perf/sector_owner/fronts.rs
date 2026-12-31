//! WHAT STEERS A SHIP IS IN FRONT WHEN ITS STATE GOES IN. In a highway's scene X4 has a controller of that scene before the one
//! that steers a ship. One that stayed on one PC, with the ship out of the scene, shuts the ship off there: nothing its owner
//! tells of its way and flight is taken in. The work is done in session/own_snap/fronts_of.h, which has the measurements;
//! here is how often it was needed, and what was in front where that did not help.
//! All are each PC's own numbers. `sown_hf_off`: such controllers that went; above 0 says that this was needed.
//! `sown_hf_off_last`: the step, the ship, how many, and 1 when it crossed or was told by itself. `sown_hf_not`: X4 was asked for
//! what steers a ship and what is in front does not steer all the same. THE GOAL IS 0. `sown_hf_not_last`: the step, the ship,
//! X4's class of what is in front and of what that holds, and why (`OWN_SNAP_FRONT_UNMADE` and the one behind it).
//! `sown_hf_ended`: the same of a ship that has ended here. NO FAULT: its owner told the way while it lived, and its end was there
//! before the turn (READING, `leave`). MEASURED in first92-0592: a2f4d in 818, a wreck that slows down, on PC 2; as many deaths on both.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate};

use super::lasts::Lasts;

/// Controllers of a scene that went from before what steers a ship.
static OFF: AtomicU64 = AtomicU64::new(0);
/// The last ships that had one.
static LAST_OFF: Lasts<4, 3> = Lasts::new();
/// Ships that nothing in front steers, behind X4's call for it.
static NOT: AtomicU64 = AtomicU64::new(0);
/// Of those that have ended here, as many.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// `OWN_SNAP_FRONT_ENDED`.
const HAS_ENDED: u32 = 2;
/// The last of those that live.
static LAST_NOT: Lasts<5, 3> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    OFF.store(0, Relaxed);
    NOT.store(0, Relaxed);
    ENDED.store(0, Relaxed);
    LAST_OFF.clear();
    LAST_NOT.clear();
}

/// In `step`: `gone` controllers went from before what steers the ship `key`, which `crosses`, or is told with its sector.
pub(super) fn off(step: u64, key: u64, gone: u32, crosses: bool) {
    OFF.fetch_add(gone.into(), Relaxed);
    LAST_OFF.add([step, key, gone.into(), crosses.into()]);
}

/// In `step`: the ship `key` has `front` before anything that steers, which holds `behind`, and `why`.
pub(super) fn is_not(step: u64, key: u64, [front, behind, why]: [u32; 3]) {
    if why & HAS_ENDED != 0 {
        ENDED.fetch_add(1, Relaxed);
        return;
    }
    NOT.fetch_add(1, Relaxed);
    LAST_NOT.add([step, key, front.into(), behind.into(), why.into()]);
}

/// The counters and the last ship of the first two kinds, for a test.
#[cfg(test)]
pub(super) fn all() -> ([u64; 3], Option<[u64; 4]>, Option<[u64; 5]>) {
    ([&OFF, &NOT, &ENDED].map(|own| own.load(Relaxed)), LAST_OFF.all().last(), LAST_NOT.all().last())
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_hf_off", OFF.load(Relaxed));
    LAST_OFF.field(row, "sown_hf_off_last");
    row.u64("sown_hf_not", NOT.load(Relaxed));
    LAST_NOT.field(row, "sown_hf_not_last");
    row.u64("sown_hf_ended", ENDED.load(Relaxed));
}

/// For one ship whose state is taken in.
mod to_c {
    use super::gate;

    x4::c_api_function! {
        [] x4sown fronts_off(key: u64, gone: u32, crosses: i32) = {
            super::off(gate::tick(), key, gone, crosses != 0);
        }
    }
    x4::c_api_function! {
        [] x4sown fronts_not(key: u64, front: u32, behind: u32, why: u32) = {
            super::is_not(gate::tick(), key, [front, behind, why]);
        }
    }
}
