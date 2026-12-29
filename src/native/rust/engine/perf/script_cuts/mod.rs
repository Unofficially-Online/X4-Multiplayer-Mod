//! What our own code does around every script X4 runs, done with less, with the same answers
//! (X4MP_SCRIPT_CUTS: 0 or unset the way before, 1 both ways asked and compared where that can be done
//! and the way before used, 2 on; one value or one for each client; X4MP_SCRIPT_CUTS_PARTS: a bit per
//! part, unset all). The parts and what is counted of them: x4::script_cuts. Each sits at its own place.
//!
//! X4MP_AB with X4MP_AB_OF=script_cuts turns them off and on between two steps, all but the guns'; that
//! one has its own name there, guns_empty.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;
use x4::script_cuts::{self, GUNS, PARTS};

use super::ab::{self, Change};
use super::{pipe_checks, switches, v3_register};

/// The parts it switches.
const PARTS_SWITCH: &CStr = c"X4MP_SCRIPT_CUTS_PARTS";
/// Every part there is.
const ALL: u32 = (1 << PARTS) - 1;
/// A setting that was not read yet.
const UNREAD: u32 = u32::MAX;

/// The switch, this client's part of it: 0, 1 or 2.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The parts, read once.
static WANTED: AtomicU32 = AtomicU32::new(UNREAD);
/// Steps with parts on.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// The switch.
fn mode() -> u32 {
    v3_register::read(c"X4MP_SCRIPT_CUTS", &MODE)
}

/// The parts the switch is for, read once.
fn wanted() -> u32 {
    let known = WANTED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 8];
    let used = switches::setting(PARTS_SWITCH, &mut text) as usize;
    let read = pipe_checks::state_of(b"2", &text[..used]) & ALL;
    WANTED.store(read, Relaxed);
    read
}

/// The parts that are on and those that are asked both ways, in a step in which the comparison in one
/// game leaves `cuts` and `guns` on.
fn parts(mode: u32, wanted: u32, cuts: bool, guns: bool) -> (u32, u32) {
    let live = if cuts { wanted & !GUNS } else { 0 } | if guns { wanted & GUNS } else { 0 };
    match mode {
        1 => (0, wanted),
        2 => (live, 0),
        _ => (0, 0),
    }
}

/// A step begins (frame thread): the parts on or off for the whole step.
pub(crate) fn step_begin() {
    let mode = mode();
    if mode == 0 {
        return;
    }
    let (on, compared) = parts(mode, wanted(), ab::on(Change::ScriptCuts), ab::on(Change::GunsEmpty));
    STEPS.fetch_add(u64::from(on != 0), Relaxed);
    script_cuts::set(on, compared);
}

/// The row's fields, only with the switch set: mode, parts, steps, how often each part was gone (in the
/// parts' order), the answers asked both ways and those not alike (must stay 0).
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    row.uint("scut_mode", mode).uint("scut_parts", wanted()).u64("scut_steps", STEPS.load(Relaxed));
    let [first, rest @ ..] = script_cuts::counts();
    row.u64("scut_done", first);
    for count in rest {
        row.append_text("/").append_u64(count);
    }
    let [both, unlike] = script_cuts::both();
    row.u64("scut_both", both).u64("scut_unlike", unlike);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guns' part goes by its own name, the others together; compared parts never run the new way.
    #[test]
    fn each_name_turns_its_own_parts() {
        assert_eq!(parts(2, ALL, true, true), (ALL, 0));
        assert_eq!(parts(2, ALL, false, true), (GUNS, 0));
        assert_eq!(parts(2, ALL, true, false), (ALL & !GUNS, 0));
        assert_eq!(parts(2, 2, true, true), (2, 0));
        assert_eq!(parts(1, ALL, true, true), (0, ALL));
        assert_eq!(parts(0, ALL, true, true), (0, 0));
    }
}
