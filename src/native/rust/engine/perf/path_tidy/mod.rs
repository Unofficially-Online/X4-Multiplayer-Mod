//! X4's searches for a path through the gates (X4MP_PATH_TIDY: 0 or unset, nothing is touched; 1 counted and
//! compared, X4 does all the work; 2 their two places taken out of the map the direct way).
//!
//! Scripts ask for a path when they send a ship somewhere, and for the jumps between two places. X4 puts the two
//! places into its map for the search and out again behind it, and for that walks the whole index of the map twice,
//! though the entries it looks for can be found directly (`tidy`; `index` reads and writes X4's trees). With 1 the
//! row also says how often the same question comes again, and with the same answer (`asked`).
//!
//! The direct way leaves the map as X4 does, byte for byte, and keeps nothing for later: the answers of all searches
//! are X4's, and a save, a Resync and a late join need nothing. It is no part of the simulation: a client whose X4 is
//! not as known goes on with X4's way, and X4MP_AB may stagger the clients (`t23s`, X4MP_AB_OF=path_tidy). Searches of
//! the interface on the frame thread count too, and those between two steps.
mod asked;
mod index;
mod sites;
mod tidy;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PATH_TIDY";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 nothing, or one of the three below.
static NOW: AtomicU32 = AtomicU32::new(0);
/// The step.
static STEP: AtomicU64 = AtomicU64::new(0);
/// Steps counted: X4's way, the direct one.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// X4 does the work; the direct way is held against it, and questions are remembered.
const COMPARED: u32 = 1;
/// The direct way.
const CUT: u32 = 2;
/// X4 does the work, the clock alone.
const COUNTED: u32 = 3;

/// The switch's value of an environment text.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARED,
        b"2" => CUT,
        _ => 0,
    }
}

/// What a step does with the switch at `mode` and the comparison in one game at `live`.
const fn now_of(mode: u32, live: bool) -> u32 {
    match (mode, live) {
        (CUT, false) => COUNTED,
        _ => mode,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 4];
    let used = switches::setting(SWITCH, &mut text) as usize;
    let read = mode_of(text.get(..used).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// What this step does (0: nothing of this module runs).
#[inline(always)]
fn now() -> u32 {
    NOW.load(Relaxed)
}

/// The column of this step's numbers: 0 X4's way, 1 the direct one.
fn way() -> usize {
    usize::from(now() == CUT)
}

/// The step.
fn step() -> u64 {
    STEP.load(Relaxed)
}

/// A number of one thread goes up: a plain store.
#[inline(always)]
fn add(number: &AtomicU64, by: u64) {
    number.store(number.load(Relaxed).wrapping_add(by), Relaxed);
}

/// Step `tick` begins (frame thread).
pub(crate) fn step_begin(tick: u64) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    NOW.store(if sites::install() { now_of(mode, ab::on(Change::PathTidy)) } else { 0 }, Relaxed);
    // A step can begin twice (`faction_present`'s look at its start, then the gate).
    if STEP.swap(tick, Relaxed) != tick && now() != 0 {
        add(&STEPS[way()], 1);
    }
}

/// X4's places back (the gate's stop).
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    sites::put_back()
}

/// `name=a/b/..` of `numbers`, each divided by `unit`.
fn all(row: &mut Row<'_>, name: &str, numbers: &[AtomicU64], unit: u64) {
    row.key(name);
    for (i, number) in numbers.iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_u64(number.load(Relaxed) / unit);
    }
}

/// The status row's fields, only with the switch set.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("pty", mode()).uint("pty_sites", sites::installed()).uint("pty_refused", sites::refused());
    row.u64("pty_step", step());
    all(row, "pty_steps", &STEPS, 1);
    asked::fields(row);
    tidy::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, 0 and anything unknown are off; only 2 has an off half, which keeps the clock.
    #[test]
    fn the_switch_picks_what_a_step_does() {
        let modes = [&b""[..], b"0", b"1", b"2", b"22"].map(mode_of);
        assert_eq!(modes, [0, 0, COMPARED, CUT, 0]);
        assert_eq!([0, COMPARED, CUT].map(|mode| now_of(mode, true)), [0, COMPARED, CUT]);
        assert_eq!([0, COMPARED, CUT].map(|mode| now_of(mode, false)), [0, COMPARED, COUNTED]);
    }
}
