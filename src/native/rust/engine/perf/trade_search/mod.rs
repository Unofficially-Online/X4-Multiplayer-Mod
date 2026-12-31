//! X4's search for trade offers in a sector, cheaper with the same result (X4MP_TRADE_SEARCH: 0 off, 1 X4's own answer
//! with ours compared beside it, 2 on: the default). In a busy save with two players far apart 0.28 ms a step less.
//!
//! A trader without a deal asks one sector after another for offers of the wares it may carry. X4 walks every
//! station, ship and building store of the sector and first asks its long filter about each (may it trade, can this
//! ship dock, the owner, the blacklist), and only then whether it offers any of the wares. Here the cheap question
//! comes first: one whose own offers cannot meet the search is passed over (`wanted`). X4's walk stays X4's: it is
//! handed a filter of ours (`asked`) in front of its own, so the offers found and their order are X4's, and with them
//! the dice that pick one of them. Nothing is remembered from one search to the next and this module writes nothing
//! into the world: a save, a Resync and a late join need nothing.
//!
//! X4's filter does one thing besides answering: asked for a relation between two factions, it takes a temporary one
//! that has run out off its list. A station passed over does not do that, so it can go later, at the next question.
//! The answer is the same before and after, and X4's own menus ask in the same way, on each PC in their own time.
//!
//! Where the sectors are shared among the PCs a station's filter feeds sums that are compared between the PCs, and the
//! offers in a sector with an owner differ: a search across such a sector's border is X4's (`tsr_border`), and so is one
//! in a space around several sectors (`sector_owner::safe::on_one_side`). That covers all who ask: X4 collects offers
//! for an action of a script, which runs in its step and is never put off, and for the player's trade menu, which every
//! PC opens for itself: those sums count the questions of scripts alone.
//!
//! X4MP_AB with X4MP_AB_OF=trade_search turns it off and on between two steps; the clock stays on, in two columns. With
//! owners only on all PCs alike (`t23`, never `t23s`): those sums count the questions, and there are fewer with ours.
mod asked;
mod sites;
mod wanted;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_TRADE_SEARCH";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 nothing, or one of the three below.
static NOW: AtomicU32 = AtomicU32::new(0);
/// Steps counted: with ours off, on.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last step counted: a step can begin twice (`faction_present`'s look at its start, then the gate).
static LAST: AtomicU64 = AtomicU64::new(0);

/// X4 answers; what ours would have passed over is held against it.
const COMPARED: u32 = 1;
/// Ours is used.
const CUT: u32 = 2;
/// The clock alone.
const COUNTED: u32 = 3;

/// The switch's value of an environment text: unset is on.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COMPARED,
        b"" | b"2" => CUT,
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

/// The counters' column of this step: 1 when ours is on.
#[inline(always)]
fn half() -> usize {
    usize::from(now() == CUT)
}

/// A number of one thread goes up: a plain store.
#[inline(always)]
fn add(number: &AtomicU64, by: u64) {
    number.store(number.load(Relaxed).wrapping_add(by), Relaxed);
}

/// Step `tick` begins (frame thread): what it does stays for the whole step.
pub(crate) fn step_begin(tick: u64) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    NOW.store(if sites::install() { now_of(mode, ab::on(Change::TradeSearch)) } else { 0 }, Relaxed);
    if now() != 0 && LAST.swap(tick, Relaxed) != tick {
        add(&STEPS[half()], 1);
    }
}

/// X4's place back (the gate's stop).
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    sites::remove()
}

/// `name=off/on` of two numbers.
fn both(row: &mut Row<'_>, name: &str, numbers: &[AtomicU64; 2]) {
    row.u64(name, numbers[0].load(Relaxed)).append_text("/").append_u64(numbers[1].load(Relaxed));
}

/// The status row's fields, unless the switch is off: `tsr_sites` is 1 while X4's search goes through ours.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("tsr", mode()).uint("tsr_sites", sites::installed()).uint("tsr_refused", sites::refused());
    both(row, "tsr_steps", &STEPS);
    asked::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is on, 0 and anything unknown are off; only 2 has an off half, which keeps the clock.
    #[test]
    fn the_switch_picks_what_a_step_does() {
        assert_eq!(
            [mode_of(b""), mode_of(b"0"), mode_of(b"1"), mode_of(b"2"), mode_of(b"22")],
            [2, 0, 1, 2, 0]
        );
        assert_eq!([now_of(0, true), now_of(0, false)], [0, 0]);
        assert_eq!([now_of(1, true), now_of(1, false)], [COMPARED, COMPARED]);
        assert_eq!([now_of(2, true), now_of(2, false)], [CUT, COUNTED]);
    }
}
