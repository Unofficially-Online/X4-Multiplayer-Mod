//! NO MISSILE STANDS IN THE LIST OF WHOM A SHIP OR A STATION MAY SHOOT AT WHEN ITS SECTOR GOES TO SOMEBODY ELSE (row 584).
//! A missile shot while its sector has an owner is there on the owner's PC alone (`missiles`). X4 leaves what is in such a list in
//! there until a script writes the list anew, long after the missile is gone.
//! MEASURED (guns584-0595w18, both logs): four torpedoes, made in 2,210 to 2,397 on player 2's PC alone, stood in the list of
//! the station c011e there until 3,183. In all five settings of its guns, 3,006 to 3,171, they were told with the list, player 1's PC
//! had none of them, and its list was four shorter each time (`sown_fg_unlike` 60 and 0). So the station could be equal in no look:
//! it was told in every round, and the last look left it out (`sown_fg_left`).
//! READING (0x4ef380): X4 passes by what is a wreck or in another sector, but it goes through a list with one name in it in
//! another way than through one with more, so a dead missile can still change whom a gun takes. No parting by it is known.
//!
//! So every PC, the owner too, takes all missiles out of the lists of all ships and stations of a sector in the steps in which every
//! PC works on the same things there: as it is handed over, before its last turn is written, as each look at it begins, and
//! as it opens (`go`). The rest of a list stays, in its order. What a look compares and what a turn tells is X4's own list as before.
//! WHAT IS OTHERWISE THAN IN X4: a missile that still flies then is no target for missile defence until a script writes the list
//! anew. A look ends most of them in that very step.
//!
//! In `PERF_SINCE`, each PC's own: `sown_lm_out`, missiles taken out, above 0 THE CASE CAME AND THIS STANDS; `sown_lm_lists`, the ships
//! and stations they were in; `sown_lm_left`, goal 0, lists that were too long to be written anew, which stay as they are; `sown_lm_us`,
//! the longest time one sector took. `X4MP_LIST_MISSILES=0`, the same on every PC: as before, for a counter-proof.
//! Not covered: a missile a gun aims at just then, which is told with the gun; and a ship that crosses by itself, whose list goes
//! with it as it is.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, net, os, registry};

use super::pieces;

/// The switch: only 0 is off.
const SWITCH: &CStr = c"X4MP_LIST_MISSILES";
/// It says so.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// See the head: `sown_lm_out`,
static OUT: AtomicU64 = AtomicU64::new(0);
/// `sown_lm_lists`,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// `sown_lm_left`
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and `sown_lm_us`.
static US: AtomicU64 = AtomicU64::new(0);

/// What C gives (session/own_snap/aims_of.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// The missiles go out of the lists of this object, when it has any: how many, and above them (`LEFT_AT`) how many lists stay as
    /// they are.
    clears: extern "C" fn(Address) -> u32,
}

/// From this bit on `Doors::clears` counts the lists that stay.
const LEFT_AT: u32 = 16;

/// See `Doors`; None: no list is touched.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
    [&OUT, &LISTS, &LEFT, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What `Doors::clears` says: the missiles that went, and the lists that stay as they are.
pub(super) const fn parts(said: u32) -> (u64, u64) {
    ((said & ((1 << LEFT_AT) - 1)) as u64, (said >> LEFT_AT) as u64)
}

/// Every PC, in one of the steps of the head, for the `objects` of a sector, by their runtime IDs.
pub(super) fn go(objects: &[Cell<u64>]) {
    let Some(doors) = DOORS.get().filter(|_| IS_ON.load(Relaxed)) else { return };
    let from = os::performance_counter();
    for own in objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of) {
        let (out, left) = parts((doors.clears)(own));
        OUT.fetch_add(out, Relaxed);
        LISTS.fetch_add((out != 0).into(), Relaxed);
        LEFT.fetch_add(left, Relaxed);
    }
    US.fetch_max(pieces::us_since(from), Relaxed);
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lm_out", OUT.load(Relaxed)).u64("sown_lm_lists", LISTS.load(Relaxed));
    row.u64("sown_lm_left", LEFT.load(Relaxed)).u64("sown_lm_us", US.load(Relaxed));
}

/// At the session's arm (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown list_missiles_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
