//! X4'S REGION THREAD RESTS FOR TWO FRAMES WHEN A REGION IS NEW. It fills the fields of rock near a player and makes a zone for
//! each of their cells, for all players' places in one pass, which our join starts in every fourth step (READING,
//! determinism/physics/mass_traffic). When a region gets its place in a star system X4 clears the word that lets a pass run
//! (0x767630), and sets it again two frames later (0xef2e60), when both of its copies of the world show the region.
//! With sectors that have owners a region may come up on one PC alone: a blast or a wreck in a sector that PC works out. A
//! pass that was due in one of these two frames was left out there, and came four steps later than on the others.
//! MEASURED (hl34-loop, kit 0534, 608): PC 2 alone moved one region more from then on and ran no pass; the two zones that pass
//! makes in a sector of everybody's came in 612 there, with the shared numbers of that step, and the worlds parted.
//! hl35-loop (0535, 1,540): 69 zones, the same way. Up to the first sharing turn both PCs had left out the same passes.
//!
//! So with sharing on a pass that is due runs on every PC, whatever region is new. What the two frames are for is not lost:
//! a pass finds a system's regions in the copy that is published, so it does not see the new one before it is in there
//! (READING, 0x4835e0), and the next pass does.
//! `sown_rt_ran`: passes begun since the session began, the same on every PC. `sown_rt_rests`: rests of X4 ended for one, each
//! PC's own; unlike says that this was needed. `sown_rt_left`: passes that were due and not begun, for X4 has no region
//! yet or no world: the same on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::region_manager::STORE_PASS_ARMED;
use x4::{Address, Row};

use super::events::count;

/// In X4's manager: a region has got its place in a star system since the world was made (0x767630 sets it, 0x9ec1d0 clears it),
pub(super) const HAS_REGIONS: usize = 0xf0;
/// and for so many frames no pass may run (0x767630 sets two, 0xef2e60 counts them).
pub(super) const REST_FRAMES: usize = 0xf4;

/// Passes begun,
static RAN: AtomicU64 = AtomicU64::new(0);
/// rests of X4 that were ended for one,
static RESTS: AtomicU64 = AtomicU64::new(0);
/// and passes that were due and not begun.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&RAN, &RESTS, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The join is about to begin the pass that is due in this step, under the lock of X4's `manager`: its thread waits, and no
/// frame runs. A rest ends here.
pub(crate) fn pass_due(manager: Address) {
    if super::requested() {
        count(if begins(manager) { &RAN } else { &LEFT });
    }
}

/// See `pass_due`. False: X4 has nothing for a pass to do.
pub(super) fn begins(manager: Address) -> bool {
    let armed = manager.offset(STORE_PASS_ARMED);
    if armed.load_plain::<i32>() != 0 {
        return true;
    }
    let left = manager.offset(REST_FRAMES);
    let rests = manager.offset(HAS_REGIONS).load_plain::<u8>() != 0;
    if !rests || left.load_plain::<i32>() <= 0 {
        return false;
    }
    left.store_plain::<i32>(0);
    armed.store_plain::<i32>(1);
    count(&RESTS);
    true
}

/// What C asks (determinism/physics/mass_traffic/region_start.h).
mod to_c {
    x4::c_api_function! { [] x4sown region_pass_due(manager: x4::Address) = super::pass_due(manager) }
}

/// The module's part of the PERF_LATEST row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_rt_ran", RAN.load(Relaxed)).u64("sown_rt_rests", RESTS.load(Relaxed));
    row.u64("sown_rt_left", LEFT.load(Relaxed));
}
