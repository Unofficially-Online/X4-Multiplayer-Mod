//! EVERYBODY WHO WAITS TO BEGIN A SCRIPT HAS THE SAME PLACE IN THE LIST ON EVERY PC. When a sector becomes everybody's the
//! people at a post there begin their scripts anew, so many in a step, the first ones of one list (`travel::start_some`). With
//! one entry more or fewer on one PC everybody behind it is a place further back or on there, and at each step's end somebody
//! begins a step later or sooner. So a person the owner named and this PC does not have waits all the same (`travel::lacks`).
//! TWO WAYS WERE LEFT IN WHICH THE OWNER'S LIST ALONE WAS ANOTHER ONE, both by small civil ships that X4 had made in the sector
//! while it had an owner, so on that PC only.
//! - The owner names the pilot of one, and in the record's step the ship lies in that sector no longer: it has crossed
//!   (`Found::Crossed`) and was left out. The others never had it, and there it waited. MEASURED, all logs: ring12-dock-0586, the
//!   record of 9,513, 301 people on the owner's PC and 302 on the two others; in 9,631 an engineer began there, on the others in
//!   9,632, and the worlds parted. ring12-tow-0584, the record of 12,222: two such ships, and in 12,386 a station's trader and
//!   its defence began a step sooner. Now whoever is found crossed leaves an empty place on every PC (`leaves_one`).
//! - It is found in the sector as that is handed over (`travel::came`). MEASURED (ring12-tow-0584, 10,691): seven more in the
//!   owner's list. Nothing parted, for 183 people take as many steps as 190 do. Now whoever has a number of this PC's own waits
//!   beside the list: they begin in the first step in which their sector lets them, take nobody's place, and nobody waits for
//!   them. A drone that was told to all (`launched`) has such a number on each PC, so it waits there on all of them.
//! `X4MP_SECTOR_PLACES`=0: whoever crossed leaves none, as before; `X4MP_SECTOR_ASIDE`=0: all who came in wait in the one list. All
//! is counted the same. The host's word is everybody's.
//! In `PERF_NOW`. The same on every PC: `sown_pl_steps`, steps in which somebody waited, and `_sum`, made of each of them and
//! how many did: unlike says that the lists were not the same, long before anybody begins in another step. Each PC's own:
//! `sown_pl_empty`, empty places, above 0 on one PC alone says that this stands and was needed, `_last`, whose the last was;
//! `_beside`, those who waited beside the list, and `_full`, those there was no room for: the goal is 0.
//! Not covered: what a person begins whose ship only one PC has, and which is still there when its sector opens, may take a number
//! all PCs share. A save made in the steps before those beside the list begin has them without a script.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, lockstep, net};

use super::events::count;

/// "0": whoever crossed leaves no place.
const SWITCH: &CStr = c"X4MP_SECTOR_PLACES";
/// "0": all who came in wait in the one list.
const ASIDE_SWITCH: &CStr = c"X4MP_SECTOR_ASIDE";
/// So many wait beside the list at most.
pub(super) const BESIDE: usize = 1 << 10;

/// Empty places,
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// and whose the last one was.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Those who waited beside the list,
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// and those who had no room there.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps in which somebody waited in the list,
static STEPS: AtomicU64 = AtomicU64::new(0);
/// and made of each and how many did.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `ASIDE_SWITCH`.
static GO_ASIDE: AtomicBool = AtomicBool::new(true);

/// Another session begins.
pub(super) fn forget() {
    [&EMPTY, &LAST, &ASIDE, &FULL, &STEPS, &SUM].iter().for_each(|own| own.store(0, Relaxed));
    for (name, own) in [(SWITCH, &IS_ON), (ASIDE_SWITCH, &GO_ASIDE)] {
        let mut text = [0u8; 2];
        let length = net::environment_variable(name, &mut text) as usize;
        own.store(text.get(..length) != Some(b"0"), Relaxed);
    }
}

/// Whoever was named with the ship or station `object` has crossed: they leave an empty place. False: none, as before.
pub(super) fn leaves_one(object: u64) -> bool {
    count(&EMPTY);
    LAST.store(object, Relaxed);
    IS_ON.load(Relaxed)
}

/// Somebody who came in has a number of this PC's own, and `used` wait beside the list: this one does, too.
pub(super) fn goes_beside(used: usize) -> bool {
    count(&ASIDE);
    if used >= BESIDE {
        count(&FULL);
    }
    GO_ASIDE.load(Relaxed) && used < BESIDE
}

/// Every PC after every step: `used` wait in the list.
pub(super) fn note(tick: u64, used: usize) {
    if used > 0 {
        count(&STEPS);
        SUM.fetch_add(mark(tick, used), Relaxed);
    }
}

/// One number of a step and how many waited in it.
pub(super) const fn mark(tick: u64, used: usize) -> u64 {
    lockstep::mix(lockstep::mix(tick) ^ used as u64)
}

/// The first `most` of `list` that nothing keeps waiting `begin`; the others move up. How many are left.
pub(super) fn begin_first<T: Copy>(
    list: &[Cell<T>],
    most: usize,
    waits: impl Fn(&T) -> bool,
    mut begin: impl FnMut(&T),
) -> usize {
    let mut left = 0;
    let mut begun = 0;
    for start in list.iter().map(Cell::get) {
        if waits(&start) || begun == most {
            list[left].set(start);
            left += 1;
            continue;
        }
        begun += 1;
        begin(&start);
    }
    left
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pl_steps", STEPS.load(Relaxed)).hex_u64("sown_pl_sum", SUM.load(Relaxed));
    row.u64("sown_pl_empty", EMPTY.load(Relaxed)).hex_u64("sown_pl_last", LAST.load(Relaxed));
    row.u64("sown_pl_beside", ASIDE.load(Relaxed)).u64("sown_pl_full", FULL.load(Relaxed));
}
