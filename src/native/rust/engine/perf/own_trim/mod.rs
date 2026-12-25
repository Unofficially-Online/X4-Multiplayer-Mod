//! Our own code on the frame thread made smaller in small cuts, with the same results (X4MP_OWN_TRIM: 0 or unset off,
//! 1 the new way made beside the old one and compared where a value could differ, 2 on; X4MP_OWN_TRIM_PARTS: a bit per
//! part, unset all). The parts and what each leaves out: x4::own_trim. Each sits at its own place:
//! 1 random/region_rng/scope_run.rs, 2 attention/view_points/attention_compute.rs, 4 x4/diagnostics/damage_capture.h,
//! 8 float/portable_math, 16 perf/pose_guard, 32 anim_clock/c_kept_advance.h.
//!
//! Only 1, 2 and 8 have something to compare: 4, 16 and 32 touch a log's numbers alone.
//! X4MP_AB with X4MP_AB_OF=own_trim turns all of it off and on between two steps.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;
use x4::own_trim::{self, REGION, TRIG, WALKS};

use super::ab::{self, Change};
use super::pipe_checks::state_of;
use super::{switches, v3_cuts};

/// The switch.
const SWITCH: &CStr = c"X4MP_OWN_TRIM";
/// The parts it switches.
const PARTS: &CStr = c"X4MP_OWN_TRIM_PARTS";
/// Every part there is.
const ALL: u32 = (1 << own_trim::PARTS) - 1;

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
    if state == 0 && !v3_cuts::requested() {
        return;
    }
    let (on, compared) = parts(state, ab::on(Change::OwnTrim));
    STEPS.fetch_add(u64::from(on != 0), Relaxed);
    let (cuts_on, cuts_compared) = v3_cuts::trims(); // X4MP_V3_CUTS asks for two of them by itself
    let on = on | cuts_on;
    own_trim::set(on, (compared | cuts_compared) & !on);
}

/// The status row's fields, only with the switch set: the mode and parts, the steps they ran in, then by part the
/// results compared, those that differed and those left to the old way.
pub(crate) fn fields(row: &mut Row<'_>) {
    let state = state();
    if state == 0 {
        return;
    }
    row.uint("otrm_mode", state >> 8).uint("otrm_parts", state & ALL).u64("otrm_steps", STEPS.load(Relaxed));
    for (name, part) in [("otrm_region", REGION), ("otrm_walks", WALKS), ("otrm_trig", TRIG)] {
        let [compared, differ, left] = own_trim::counts(part);
        row.u64(name, compared);
        for count in [differ, left] {
            row.append_text("/").append_u64(count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL, parts, state_of};

    /// Unset and 0 are off, 1 compares and never runs the new way, 2 runs it in the steps the comparison leaves on.
    #[test]
    fn the_switch_picks_the_parts() {
        assert_eq!(parts(state_of(b"", b""), true), (0, 0));
        assert_eq!(parts(state_of(b"0", b"3"), true), (0, 0));
        assert_eq!(parts(state_of(b"1", b""), true), (0, ALL));
        assert_eq!(parts(state_of(b"1", b"9"), false), (0, 9));
        assert_eq!(parts(state_of(b"2", b""), true), (ALL, 0));
        assert_eq!(parts(state_of(b"2", b"0x12"), true), (0x12, 0));
        assert_eq!(parts(state_of(b"2", b""), false), (0, 0));
    }

    /// The counters of one part are its own.
    #[test]
    fn a_part_counts_for_itself() {
        use x4::own_trim::{CLOCKS, KILLS, compared, counts, left};
        let before = counts(KILLS);
        compared(CLOCKS, true);
        compared(CLOCKS, false);
        left(CLOCKS);
        assert_eq!((counts(CLOCKS), counts(KILLS)), ([2, 1, 1], before));
    }
}
