//! Who is seen on the monitor while a ship calls its player.
//!
//! X4 shows a call as a small scene: a room, a camera, and a double of the caller, which the camera's own update makes a step
//! after the start. While a script of every PC calls, all have that scene and all make the double in one step. The pilot of a ship
//! in an owned sector calls on the owner's PC alone, and so does its scene.
//!
//! MEASURED (b1-0570-trade3, both logs): in step 5,196 player 1's PC alone began the call of a pilot, and in 5,197 it took one
//! shared number for his double and gave it a name for all. The next shared number was the only thing in the world that was not the
//! same in 5,198, and the game parted by it.
//!
//! WHAT IS DONE. With owners the double has a number of this PC's own list and no name for all
//! (determinism/creation/runtime_ids/routes_resolve), on every PC and for every call: nobody has to know who else sees it. It
//! stands in the scene, in no sector, and is gone with it; no script of the world names it.
//!
//! COUNTED, in `PERF_SINCE`: `sown_cs_doubles`, how many numbers were given so on this PC. Unlike on two PCs: one of them saw a call
//! the other did not have, and the numbers would have parted.
//!
//! Not covered: the room of the scene has this PC's own number, as before, but still a name for all.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

/// See the module's head.
static DOUBLES: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    DOUBLES.store(0, Relaxed);
}

/// X4 is about to give a number to the double of somebody who calls, or to a part of it. True: it is to be one of this PC's own.
pub(crate) fn has_own_number() -> bool {
    let is_own = super::is_near();
    DOUBLES.fetch_add(is_own.into(), Relaxed);
    is_own
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cs_doubles", DOUBLES.load(Relaxed));
}
