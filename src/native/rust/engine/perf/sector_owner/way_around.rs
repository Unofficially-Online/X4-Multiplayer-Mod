//! WHAT ONE PC ALONE HAS IS IN NO SHIP'S WAY. A ship on a curve asks X4's route calculator for a way, with a list of the things near
//! its path to fly round. In it are also the signs beside a highway, which each PC's X4 puts up for its own player and which have no
//! key (`road_signs`).
//! MEASURED (row 550, r60on-day-0595w7): player 1 came into e3e, which had just been handed back to every PC, and PC 1 had put up two
//! signs there. At 43,747 the ship c0f80 asked: 53 things on PC 1, 51 on PC 2, the two more without a key; PC 1 led it round and
//! the game parted at 43,750 by this one ship. That the two were these signs is INFERENCE, which `sown_wa_signs` settles.
//!
//! So while sectors have owners, what has no key that every PC knows stands behind the list's end for as long as X4's calculator
//! works, and then within it again: the list holds a reference to each, and who asked gives them back. X4's calculator reads the
//! list from its begin to its end and changes nothing in it (READING, 0xec0cb0), and the one who asked waits for a flag that is
//! set behind it (0x1099650). In a sector with an owner it is the same: that ship flies on elsewhere one day.
//! Not covered: a sign that a ship or a shot meets, and the ways of ships that dock (0xecc6f0).
//!
//! `X4MP_WAY_AROUND=0`, for the red game: the list stays whole, and all is counted as before.
//! In `PERF_NEXT`, each PC's own: `sown_wa_lists`, lists with such a thing in them; `sown_wa_signs`, things in them that are there
//! for the looks alone; `sown_wa_others`, others without a key, goal 0: a real thing a ship would no longer fly round.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

/// See the head.
const SWITCH: &CStr = c"X4MP_WAY_AROUND";
static IS_ON: AtomicBool = AtomicBool::new(true);
static LISTS: AtomicU64 = AtomicU64::new(0);
static SIGNS: AtomicU64 = AtomicU64::new(0);
static OTHERS: AtomicU64 = AtomicU64::new(0);

/// A list of things to fly round is looked through for those without a key.
pub(crate) fn looks() -> bool {
    super::requested()
}

/// One had `signs` things that are there for the looks alone and `others` without a key. They are to be left out.
pub(crate) fn leaves_out(signs: usize, others: usize) -> bool {
    LISTS.fetch_add(1, Relaxed);
    SIGNS.fetch_add(signs as u64, Relaxed);
    OTHERS.fetch_add(others as u64, Relaxed);
    IS_ON.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    [&LISTS, &SIGNS, &OTHERS].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wa_lists", LISTS.load(Relaxed)).u64("sown_wa_signs", SIGNS.load(Relaxed));
    row.u64("sown_wa_others", OTHERS.load(Relaxed));
}
