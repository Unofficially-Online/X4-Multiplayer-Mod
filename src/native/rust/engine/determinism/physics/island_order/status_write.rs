//! The ISLAND_ORDER status row: rekeying, the sorts, constraints, unkeyed bodies, ties, pointer-like words, bad
//! point counts, restored, the stage, the failures and what orders a nameless body (C: iorder_status).
use x4::{Ordering, Row};

use super::state::STATE;

/// The row into `row` (begun and ended by the caller).
pub fn write_status(row: &mut Row<'_>) {
    row.int("installed", i32::from(STATE.installed.is_set() && STATE.rekey.is_set()));
    row.u64("sorts", STATE.sorts.get());
    row.u64("constraints", STATE.constraints.get());
    row.u64("unkeyed", STATE.unkeyed.get());
    row.u64("ties", STATE.ties.get());
    row.u64("pointerish", STATE.pointerish.get());
    row.u64("badcount", STATE.badcount.get());
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.text("nameless", "place");
}
