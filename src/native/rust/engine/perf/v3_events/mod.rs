//! X4's due events made cheaper with the same results (X4MP_V3_EVENTS: 0 or unset off, 1 counted, and the cut's answer
//! compared with X4's, 2 counted and cut).
//!
//! `kinds` counts and times each delivery by the event's kind, X4's part and ours apart, and what the scripts'
//! conditions answered. `guard` is the cut: a script that asks how many radar contacts of a class (and owner) a ship
//! has, at least one, gets its "no" from a look over the contacts, without X4 building a filter and a list for it.
//! `contacts` (X4MP_V3_CONTACTS) lets it answer more of them.
//! `touches` (X4MP_EVENT_TOUCH, a part of its own) counts what an event changes beside its target.
//! `ahead` (X4MP_V3_EVENTS_AHEAD, a part of its own) brings the objects of the next few events into the processor's
//! cache.
//!
//! X4MP_AB with X4MP_AB_OF=v3_events turns the cut off and on between two steps; the counters stay on, in two columns.
pub(crate) mod ahead;
mod contacts;
pub(crate) mod guard;
pub(crate) mod kinds;
mod sites;
pub(crate) mod touches;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_EVENTS";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 nothing, 1 counts and compares, 2 counts and cuts, 3 counts only (the off half).
static NOW: AtomicU32 = AtomicU32::new(0);
/// Steps counted: with the cut off, on.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The step before.
static LAST: AtomicU64 = AtomicU64::new(0);

/// The cut's answer is compared with X4's.
pub(super) const COMPARED: u32 = 1;
/// The cut's answer is used.
pub(super) const CUT: u32 = 2;
/// The counters alone.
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
pub(super) fn now() -> u32 {
    NOW.load(Relaxed)
}

/// The counters' column of this step: 1 when the cut is on.
#[inline(always)]
pub(super) fn half() -> usize {
    usize::from(now() == CUT)
}

/// A number of one thread goes up: a plain store.
#[inline(always)]
pub(super) fn add(number: &AtomicU64, by: u64) {
    number.store(number.load(Relaxed).wrapping_add(by), Relaxed);
}

/// Step `tick` begins (frame thread): what it does stays for the whole step.
pub(crate) fn step_begin(tick: u64) {
    let live = ab::on(Change::V3Events);
    ahead::step_begin(live);
    touches::step_begin();
    let mode = mode();
    if mode == 0 {
        return;
    }
    if tick != LAST.load(Relaxed).wrapping_add(1) {
        guard::forget(); // another world may have come: a runtime ID can be another object's there
    }
    LAST.store(tick, Relaxed);
    kinds::step_begin();
    NOW.store(if sites::install() { now_of(mode, live) } else { 0 }, Relaxed);
    if now() != 0 {
        add(&STEPS[half()], 1);
    }
}

/// X4's two places back (the gate's stop).
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    ahead::step_begin(false);
    sites::remove()
}

/// The status row's fields, only with the switch set.
pub(crate) fn fields(row: &mut Row<'_>) {
    ahead::fields(row);
    if mode() == 0 {
        return;
    }
    row.uint("v3ev", mode()).uint("v3ev_sites", sites::installed()).uint("v3ev_refused", sites::refused());
    row.u64("v3ev_steps", STEPS[0].load(Relaxed)).append_text("/").append_u64(STEPS[1].load(Relaxed));
    guard::fields(row);
    contacts::fields(row);
    kinds::fields(row);
}

/// The conditions seen, a few in each row in turn: a part of the row that may be left out.
pub(crate) fn seen_fields(row: &mut Row<'_>) {
    if mode() != 0 {
        guard::seen_fields(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, 0 and anything unknown are off; only 2 has an off half, which still counts.
    #[test]
    fn the_switch_picks_what_a_step_does() {
        assert_eq!(
            [mode_of(b""), mode_of(b"0"), mode_of(b"1"), mode_of(b"2"), mode_of(b"22")],
            [0, 0, 1, 2, 0]
        );
        assert_eq!([now_of(0, true), now_of(0, false)], [0, 0]);
        assert_eq!([now_of(1, true), now_of(1, false)], [COMPARED, COMPARED]);
        assert_eq!([now_of(2, true), now_of(2, false)], [CUT, COUNTED]);
    }
}
