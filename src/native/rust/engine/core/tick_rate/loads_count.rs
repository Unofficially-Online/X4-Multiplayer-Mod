//! Load reports (advisory, never part of the simulation): each step's busy time, and twice a second the NGLOAD
//! line for the relay: NGLOAD|1|token|slot|tick|mean_busy_us|steps|max_busy_us|hz|frame_us.
use core::ffi::{c_int, c_uint};

use x4::{CText, Row};

use super::c_api::tick_hz;
use super::state::STATE;
use super::types::{LOAD_US, STALL_US};

/// One step's start `at` (performance counter) with the idle time before it (pace hold, permit wait, midstep
/// MoveWorker) (C's trate_load_note).
pub fn note(at: i64, freq: i64, idle_us: u64) {
    crate::perf::step_breakdown::note_idle(idle_us);
    if STATE.armed.get() == 0 || freq <= 0 {
        return;
    }
    if STATE.load_last.get() != 0 && at > STATE.load_last.get() {
        let period = (at.wrapping_sub(STATE.load_last.get()).wrapping_mul(1_000_000) / freq) as u64;
        if period > u64::from(STALL_US) {
            STATE.load_stalls.bump();
        } else {
            let busy = period.saturating_sub(idle_us);
            STATE.load_sum_us.set(STATE.load_sum_us.get().wrapping_add(busy));
            STATE.load_n.bump();
            if busy > STATE.load_max_us.get() {
                STATE.load_max_us.set(busy);
            }
        }
    }
    if STATE.load_since.get() == 0 {
        STATE.load_since.set(at);
    }
    STATE.load_last.set(at);
}

/// A report is due at `now`: armed, half a second since the window opened, with steps in it.
pub fn report_due(now: i64, freq: i64) -> bool {
    STATE.armed.get() != 0
        && freq > 0
        && STATE.load_since.get() != 0
        && now.wrapping_sub(STATE.load_since.get()).wrapping_mul(1_000_000) / freq >= i64::from(LOAD_US)
        && STATE.load_n.get() != 0
}

/// Writes the due report into `row` and opens the next window at `now` (C's trate_load_report after its checks):
/// the length, or 0 when it does not fit (the window is reset either way).
pub fn write_report(
    row: &mut Row<'_>,
    now: i64,
    token: CText,
    slot: c_uint,
    tick: u64,
    frame_us: u64,
) -> c_int {
    row.append_text("NGLOAD|1|").append_ctext(token);
    row.append_text("|").append_uint(slot);
    row.append_text("|").append_u64(tick);
    row.append_text("|").append_u64(STATE.load_sum_us.get() / STATE.load_n.get());
    row.append_text("|").append_u64(STATE.load_n.get());
    row.append_text("|").append_u64(STATE.load_max_us.get());
    row.append_text("|").append_uint(tick_hz());
    row.append_text("|").append_u64(frame_us);
    let n = row.end();
    STATE.load_since.set(now);
    STATE.load_max_us.set(0);
    STATE.load_n.set(0);
    STATE.load_sum_us.set(0);
    if n == 0 {
        return 0;
    }
    STATE.load_reports.bump();
    n
}
