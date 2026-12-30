//! The player_timer status row (C: pt_status).
use x4::{Ordering, Row};

use super::state::{CALLS, STATE};

/// installed, calls, the admitted counters, the deadline bits, fires, objects, restored, stage, failures.
pub fn status(row: &mut Row<'_>) {
    timer(row);
    super::fleet_pass::fields(row);
    super::memory_pass::fields(row);
}

/// The timer's own part.
pub(super) fn timer(row: &mut Row<'_>) {
    let counts = &STATE.counts;
    let deadlines = &STATE.deadlines;
    row.int("installed", STATE.installed.raw());
    row.i64("calls", CALLS.load(Ordering::Relaxed));
    row.u64("admitted", counts.admitted.get());
    row.u64("rebased", counts.rebased.get());
    row.u64("first", counts.first.get());
    row.hex64("before", deadlines.before.get());
    row.hex64("due", deadlines.after.get());
    row.hex64("autopilot_due", deadlines.autopilot.get());
    row.u64("fires", counts.fires.get());
    row.u64("last_fire", counts.last_fire.get());
    row.hex64("next", deadlines.next.get());
    row.uint("objects", STATE.object_count.get());
    row.u64("unreadable", counts.unreadable.get());
    row.u64("full", counts.full.get());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::Relaxed));
}
