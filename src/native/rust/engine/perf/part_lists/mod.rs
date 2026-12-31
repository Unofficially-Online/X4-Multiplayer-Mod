//! X4's walk over the parts of ships and stations, only to the parts that do something (`X4MP_PART_LISTS`: 0 or unset
//! off, 1 on, 2 X4's own walk with our lists held against the tree beside it).
//!
//! In every step X4 calls the Move of every part in the sectors with a player: some seven to ten thousand. Four in ten
//! have nothing to do: no animations, no body to carry along, and for a controller of their movement one whose update
//! is an empty function. X4 finds that out anew each time, part by part. Which parts hang on a ship and which of them
//! work changes about once in a step in the whole place, so each owner has a list of its working parts (`list`), and
//! the walk goes along it. X4's order stays, each part is still called by X4's own way, and where X4 changes the tree
//! or sets a part to work the lists above are marked (`doors`): then the rest of that walk is X4's.
//!
//! No part of the simulation: the parts left out do nothing, so one PC may have the switch where another has not, and
//! a save, a Resync and a late join need nothing. `X4MP_AB` with `X4MP_AB_OF=part_lists` turns it off and on in one
//! game. One list in a thousand is held against the tree in each step; one that is wrong turns the switch off
//! (`pl_wrong=`, wanted 0).
//!
//! `X4MP_QUIET_ANIMS=1` goes one step further: a part whose animations have nothing to start or stop is at rest too,
//! and where a part is called for something else, X4's look through its animations is left out (`quiet`).
//!
//! It works in the hook of Positional::Move (`m2_bypasses`), which X4 comes to for every owner and we for the plain
//! parts, and only in the step's own walk (`walk_root`). Threads: those of the walk, each owner on one of them.
mod doors;
mod list;
mod part;
mod quiet;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::ab::{self, Change};
use super::m2_bypasses::dispatch;
use super::{switches, walk_root};

/// The switch.
const SWITCH: &CStr = c"X4MP_PART_LISTS";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 X4's walk, or one of the two below.
static NOW: AtomicU32 = AtomicU32::new(0);
/// Steps with ours off, on.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last step.
static LAST: AtomicU64 = AtomicU64::new(0);
/// The lists are used.
const ON: u32 = 1;
/// X4 walks, the lists are only made and checked.
const COMPARED: u32 = 2;

/// The switch's value of an environment text.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => ON,
        b"2" => COMPARED,
        _ => 0,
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

/// A step begins (frame thread, no walk runs): what it does stays for the whole step.
pub(crate) fn step_begin(step: u64) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    part::prepare();
    quiet::prepare();
    let last = LAST.swap(step, Relaxed);
    if step != last && step != last.wrapping_add(1) {
        list::forget(); // a join or a Resync puts its own flags into the animations
        quiet::forget();
    }
    let ready = doors::ensure() && !list::wrong();
    list::step_begin(step, if mode == COMPARED { 1 } else { list::SPOT });
    let now = if ready && ab::on(Change::PartLists) { mode } else { 0 };
    NOW.store(now, Relaxed);
    STEPS[usize::from(now != 0)].fetch_add(1, Relaxed);
}

/// In the place of X4's Positional::Move of `object`; false: X4 has to do it (nothing was done).
#[inline]
pub(crate) fn run(object: usize) -> bool {
    let now = NOW.load(Relaxed);
    if now == 0 || !walk_root::inside() {
        return false;
    }
    let object = Address::new(object);
    if part::space(object) || !dispatch::no_walk_mesh(object) {
        return false;
    }
    let (quiet, mut rate) = quiet::passes(object);
    if !quiet {
        return false;
    }
    if now == COMPARED {
        list::compared(object);
        return false;
    }
    let mover = part::mover(object);
    if rate || mover.is_some() {
        let Some(time) = part::time() else { return false };
        if let Some((update, controller)) = mover {
            update(controller, time);
            rate = quiet::behind(object, time);
        }
        if rate {
            quiet::rate(object, time);
        }
    }
    list::walked(object);
    true
}

/// In the place of X4's walk over the parts of `object`, whose own work somebody else has found to be none; false:
/// X4's walk has to do.
#[inline]
pub(crate) fn below(object: usize) -> bool {
    let object = Address::new(object);
    let ours = NOW.load(Relaxed) == ON && walk_root::inside() && !part::space(object);
    if ours {
        list::walked(object);
    }
    ours
}

/// `change` is X4's setting of `part`'s movement controller (`pipe_hud::view_switch`'s door).
#[inline]
pub(crate) fn controller_set(part: usize, change: impl FnOnce() -> usize) -> usize {
    doors::working(part, change)
}

/// `change` is X4's `Component::ChangeParent` of `part` (`perf::parent_door`'s shared door).
#[inline]
pub(crate) fn parent_moving(part: usize, change: impl FnOnce() -> usize) -> usize {
    doors::moving(part, change)
}

/// X4's code back, all lists given up (the gate's stop).
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    let back = doors::restore();
    list::forget();
    quiet::forget();
    back
}

/// The status row's fields, only with the switch set.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("pl", mode()).uint("pl_doors", doors::state());
    row.u64("pl_steps", STEPS[0].load(Relaxed)).append_text("/").append_u64(STEPS[1].load(Relaxed));
    list::fields(row);
    quiet::fields(row);
}
