//! What our own code does on the frame thread for nothing, taken out (X4MP_V3_CUTS: 0 or unset off, 1 both ways made and
//! compared where a value could differ, 2 on; X4MP_V3_CUTS_PARTS: a bit per part, unset all but 4). The same results.
//!
//! Part 1 (`HOOKS`): the move bypass and the turret / script compare cache (`m2_bypasses`, `m3_bypasses`' script half) are
//! never put in: X4's own functions run, without a detour. For the whole game: X4MP_AB cannot turn it, a comparison takes
//! two games (or X4MP_AB_OF=move,script, which leaves the detours in both halves).
//! Part 2 (`FIELDS`): a region's Move without the two walks over its damage fields (x4::own_trim::REGION).
//! Part 4 (`ROWS`): the module status rows of a status step made one after another on the steps behind it, not all in one
//! (the probe asks `rows_later` on a status step): as many rows, each at the same step on every client. Not among the
//! parts an unset X4MP_V3_CUTS_PARTS means (`UNSET`) until a game has shown it.
//! Part 8 (`CLOCK`): x4::os::now_ns by one multiplication, not a question for the frequency and a 128-bit division.
//!
//! Only 2 and 8 have something to compare. X4MP_AB with X4MP_AB_OF=v3_cuts turns 2, 4 and 8 off and on between two steps.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::own_trim::{self, REGION};
use x4::{Row, os};

use super::ab::{self, Change};
use super::pipe_checks::state_of;
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_CUTS";
/// The parts it switches.
const PARTS: &CStr = c"X4MP_V3_CUTS_PARTS";
/// Two hooks that cost more than they save stay out.
const HOOKS: u32 = 1;
/// The region's field walks.
const FIELDS: u32 = 2;
/// The log's status rows, one after another.
const ROWS: u32 = 4;
/// The clock.
const CLOCK: u32 = 8;
/// Every part there is.
const ALL: u32 = HOOKS | FIELDS | ROWS | CLOCK;
/// The parts when none are named.
const UNSET: u32 = ALL & !ROWS;

/// The settings as `mode << 8 | parts`, `UNREAD` before the first question.
static STATE: AtomicU32 = AtomicU32::new(UNREAD);
/// `STATE` before the switch was read.
const UNREAD: u32 = u32::MAX;
/// The parts that run the new way in this step.
static NOW: AtomicU32 = AtomicU32::new(0);
/// Steps with parts on, status steps whose rows were made behind them, clock readings compared, those that differed.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// The settings, read once.
fn state() -> u32 {
    let known = STATE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let (mut switch, mut parts) = ([0u8; 8], [0u8; 8]);
    let used = switches::setting(SWITCH, &mut switch) as usize;
    let parts_used = switches::setting(PARTS, &mut parts) as usize;
    let read = settings(&switch[..used], &parts[..parts_used]);
    STATE.store(read, Relaxed);
    read
}

/// `STATE` from the two settings: only parts there are, 0 when none is left.
fn settings(switch: &[u8], parts: &[u8]) -> u32 {
    let state = state_of(switch, parts);
    let known = state & if parts.is_empty() { UNSET } else { ALL };
    if known == 0 { 0 } else { (state & !0xff) | known }
}

/// The parts of `state` that run the new way in a step that the comparison leaves on (`live`).
fn parts_on(state: u32, live: bool) -> u32 {
    if state >> 8 != 2 {
        0
    } else if live {
        state & ALL
    } else {
        state & HOOKS
    }
}

/// The own_trim parts for `on` running and `compared` compared.
fn trims_of(on: u32, compared: u32) -> (u32, u32) {
    let of = |parts: u32, part: u32, trim: u32| if parts & part != 0 { trim } else { 0 };
    (of(on, FIELDS, REGION), of(compared, FIELDS, REGION))
}

/// Whether the switch is set at all.
pub(crate) fn requested() -> bool {
    state() != 0
}

/// Part 1 on: the two hooks are not put in (for the whole game).
pub(crate) fn hooks_out() -> bool {
    parts_on(state(), true) & HOOKS != 0
}

/// A step begins (frame thread): the parts on or off for the whole step.
pub(crate) fn step_begin() {
    let state = state();
    if state == 0 {
        return;
    }
    let on = parts_on(state, ab::on(Change::V3Cuts));
    if NOW.swap(on, Relaxed) != on {
        let _ = os::clock_short(on & CLOCK != 0);
    }
    if on & !HOOKS != 0 {
        COUNTS[0].fetch_add(1, Relaxed);
    }
    if state >> 8 == 1
        && state & CLOCK != 0
        && let Some(same) = os::clock_compared()
    {
        COUNTS[2].fetch_add(1, Relaxed);
        COUNTS[3].fetch_add(u64::from(!same), Relaxed);
    }
}

/// The parts of X4MP_OWN_TRIM this switch asks for in this step: on, compared.
pub(crate) fn trims() -> (u32, u32) {
    let state = state();
    trims_of(NOW.load(Relaxed), if state >> 8 == 1 { state & ALL } else { 0 })
}

/// A status step (the probe asks, frame thread): its rows are made on the steps behind it.
pub(crate) fn rows_later() -> bool {
    let later = NOW.load(Relaxed) & ROWS != 0;
    COUNTS[1].fetch_add(u64::from(later), Relaxed);
    later
}

/// The status row's fields, only with the switch set: the mode and parts, the steps they ran in, the status steps whose
/// rows came later, the clock readings compared / differing, the regions' Moves compared / differing / unread.
pub(crate) fn fields(row: &mut Row<'_>) {
    let state = state();
    if state == 0 {
        return;
    }
    let [steps, later, compared, differ] = COUNTS.each_ref().map(|n| n.load(Relaxed));
    row.uint("vcut_mode", state >> 8).uint("vcut_parts", state & ALL).u64("vcut_steps", steps);
    row.u64("vcut_hooks_out", u64::from(hooks_out())).u64("vcut_rows_later", later);
    row.u64("vcut_clock", compared).append_text("/").append_u64(differ);
    let [regions, regions_differ, unread] = own_trim::counts(REGION);
    row.u64("vcut_region", regions).append_text("/").append_u64(regions_differ);
    row.append_text("/").append_u64(unread);
}

#[cfg(test)]
mod tests {
    use super::{ALL, CLOCK, FIELDS, HOOKS, REGION, ROWS, UNSET, parts_on, settings as set, trims_of};

    /// Unset and 0 are off, 1 never runs the new way, 2 runs it; the hooks stay out in both halves of a comparison.
    #[test]
    fn the_switch_picks_the_parts() {
        assert_eq!((set(b"", b""), set(b"0", b"15"), set(b"2", b"0"), set(b"2", b"0x80")), (0, 0, 0, 0));
        assert_eq!(parts_on(set(b"1", b""), true), 0);
        assert_eq!((parts_on(set(b"2", b""), true), UNSET), (UNSET, 11));
        assert_eq!((parts_on(set(b"2", b"15"), true), set(b"2", b"255")), (ALL, set(b"2", b"15")));
        assert_eq!(set(b"2", b"27"), set(b"2", b"")); // 16 was a part once
        assert_eq!(parts_on(set(b"2", b""), false), HOOKS);
        assert_eq!(parts_on(set(b"2", b"14"), true), FIELDS | ROWS | CLOCK);
        assert_eq!(parts_on(set(b"2", b"14"), false), 0);
    }

    /// One part is own_trim's, and it has something to compare.
    #[test]
    fn the_trims_asked_for() {
        assert_eq!(trims_of(ALL, 0), (REGION, 0));
        assert_eq!(trims_of(0, ALL), (0, REGION));
        assert_eq!(trims_of(CLOCK | HOOKS, ROWS), (0, 0));
    }

    /// The clock's two ways on this PC's own counter: never another value, and the switch keeps the time going on.
    #[test]
    fn the_clocks_agree() {
        assert!((0..100_000).all(|_| x4::os::clock_compared() != Some(false)));
        let mut last = x4::os::now_ns();
        for turn in 0..1_000 {
            let _ = x4::os::clock_short(turn % 2 == 0);
            let now = x4::os::now_ns();
            assert!(now >= last && now - last < 10_000_000_000);
            last = now;
        }
        let _ = x4::os::clock_short(false);
    }
}
