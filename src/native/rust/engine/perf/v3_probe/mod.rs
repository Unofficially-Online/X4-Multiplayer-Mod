//! Calls of the probe made cheaper, with the same bytes and the same receipts (X4MP_V3_PROBE: 0 or unset off, 1 the
//! new way made beside the old one and compared, 2 on; X4MP_V3_PROBE_PARTS: a bit per part, unset all). The parts and
//! what is counted of them: x4::v3_probe. Each sits at its own place: 1 determinism/physics/hit_native/access.h (C),
//! 2 players/factions/research_owner (lists_kept.rs), 4 the probe's looks for the log, every fourth step, and its
//! texts made for a number (Lua; nothing to compare), 8 x4/diagnostics/motion_spaces.h (C), 16
//! diagnostics/lua/motion_beside.h (C; nothing is compared under 1), 32 core/net/bulk_lane.h (C; the same).
//!
//! X4MP_AB with X4MP_AB_OF=v3_probe turns all of it off and on between two steps.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;
use x4::lua::Lua;
use x4::v3_probe::{self, BAYS, Count, HITS, LOOKS, PIECES, RESEARCH, SENDS};

use super::ab::{self, Change};
use super::pipe_checks::state_of;
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_PROBE";
/// The parts it switches.
const PARTS: &CStr = c"X4MP_V3_PROBE_PARTS";
/// Every part there is.
const ALL: u32 = (1 << v3_probe::PARTS) - 1;

/// The settings as `mode << 8 | parts`, `UNREAD` before the first step.
static STATE: AtomicU32 = AtomicU32::new(UNREAD);
/// `STATE` before the switch was read.
const UNREAD: u32 = u32::MAX;
/// Steps with the parts on.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// The settings, read once.
fn state() -> u32 {
    let known = STATE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let (mut switch, mut parts) = ([0u8; 8], [0u8; 8]);
    let used = switches::setting(SWITCH, &mut switch) as usize;
    let parts_used = switches::setting(PARTS, &mut parts) as usize;
    let read = state_of(&switch[..used], &parts[..parts_used]);
    STATE.store(read, Relaxed);
    read
}

/// The parts that are on and those that are compared, for a step with the comparison in one game at `live`.
fn parts(state: u32, live: bool) -> (u32, u32) {
    match (state >> 8, live) {
        (1, _) => (0, state & ALL),
        (2, true) => (state & ALL, 0),
        _ => (0, 0),
    }
}

/// A step begins (frame thread): the parts on or off for the whole step.
pub(crate) fn step_begin() {
    let state = state();
    if state == 0 {
        return;
    }
    let (on, compared) = parts(state, ab::on(Change::V3Probe));
    STEPS.fetch_add(u64::from(on != 0), Relaxed);
    v3_probe::set(on, compared);
}

/// `gate.path_parallel_status('v3_probe', n)` (the probe, once a step, frame thread): 1 when its looks rest three steps
/// of four in this step, 0 when not, nil when that part is not named; `n` looks that rested since it last told are counted.
pub(crate) fn lua_looks(lua: &mut Lua) -> i32 {
    let state = state();
    if state >> 8 != 2 || state & LOOKS == 0 {
        lua.push_nil();
        return 1;
    }
    let rested = lua.number(2);
    if (1.0..=1e6).contains(&rested) {
        v3_probe::count(LOOKS, Count::Done, x4::float::to_u64_c(rested));
    }
    lua.push_number(f64::from(u8::from(v3_probe::on(LOOKS))));
    1
}

/// The status row's fields, only with the switch set: the mode and parts, the steps they ran in, then by part the
/// results compared, those that differed, those left to the old way and those the new way made alone.
pub(crate) fn fields(row: &mut Row<'_>) {
    let state = state();
    if state == 0 {
        return;
    }
    row.uint("v3p_mode", state >> 8).uint("v3p_parts", state & ALL).u64("v3p_steps", STEPS.load(Relaxed));
    let shown = [
        ("v3p_hits", HITS),
        ("v3p_research", RESEARCH),
        ("v3p_looks", LOOKS),
        ("v3p_bays", BAYS),
        ("v3p_pieces", PIECES),
        ("v3p_sends", SENDS),
    ];
    for (name, part) in shown {
        let [compared, rest @ ..] = v3_probe::counts(part);
        row.u64(name, compared);
        for count in rest {
            row.append_text("/").append_u64(count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL, parts, state_of};
    use x4::v3_probe::{Count, HITS, LOOKS, RESEARCH, compared, count, counts, x4_v3_probe_count};

    /// Unset and 0 are off, 1 compares and never runs the new way, 2 runs it in the steps the comparison leaves on.
    #[test]
    fn the_switch_picks_the_parts() {
        assert_eq!(parts(state_of(b"", b""), true), (0, 0));
        assert_eq!(parts(state_of(b"0", b"3"), true), (0, 0));
        assert_eq!((parts(state_of(b"1", b""), true), ALL), ((0, ALL), 63));
        assert_eq!(parts(state_of(b"1", b"2"), false), (0, 2));
        assert_eq!(parts(state_of(b"2", b""), true), (ALL, 0));
        assert_eq!(parts(state_of(b"2", b"4"), true), (LOOKS, 0));
        assert_eq!(parts(state_of(b"2", b""), false), (0, 0));
    }

    /// The counters of one part are its own; a part there is not counts nothing.
    #[test]
    fn a_part_counts_for_itself() {
        let before = counts(RESEARCH);
        compared(HITS, true);
        x4_v3_probe_count(HITS, 0);
        x4_v3_probe_count(HITS, -1);
        count(HITS, Count::Left, 3);
        count(0, Count::Left, 1);
        count(1 << 30, Count::Left, 1);
        assert_eq!((counts(HITS), counts(RESEARCH)), ([2, 1, 3, 1], before));
    }
}
