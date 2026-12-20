//! The MoveWorker's due time for the midstep picture (C's due.h: rmid_skip_why, rmid_due_plan): half way to the
//! next step's picture, or under 'even' pacing the middle of this step's own work; never closer to the next
//! picture than half a frame interval. Writes the due time, the drawn share of the step (core/gate.c's rmid_s)
//! and the present time (rmid_present).
use x4::{Address, CText};

use super::c_api;
use super::state::STATE;
use super::types::{Pacing, RF_MARGIN_US};

/// One million: microseconds per second.
const US_PER_SECOND: i64 = 1_000_000;
/// The draw's own cost assumed before one is measured: a 500th of a second (C's `rf_freq() / 500`).
const FIRST_ESTIMATE_PER_SECOND: i64 = 500;

/// C's rmid_skip_why: the skip's reason kept, its counter (the caller's) counted; false.
/// `counter` is a C counter's address (the kept worker's `&rmid_skip_ready` .. or render_frames' `&rf_pass_live`).
pub fn skip_why(why: CText, counter: Address) -> bool {
    STATE.skip.set(why);
    counter.store_plain::<u64>(counter.load_plain::<u64>().wrapping_add(1));
    false
}

/// C's rmid_due_plan(now): true with rmid_due / rmid_s / rmid_present written when the picture fits before the
/// next one; false when there is no tick, no step start, or it would come too close to the next picture.
pub fn due_plan(now: i64) -> bool {
    let hz = c_api::tick_hz();
    let freq = c_api::rf_freq();
    let step = if hz != 0 { freq / i64::from(hz) } else { 0 };
    let interval = if c_api::rf_interval() > 0 { c_api::rf_interval() } else { step / 2 };
    let start = STATE.step_start.get();
    if step <= 0 || start == 0 {
        return false;
    }
    // Protect high-Hz cadence (45..120 Hz): skip midstep draws when step busy + draw cost would
    // exceed 80% of the step budget and push the relay into a down-step feedback spiral.
    if hz >= 45 {
        let busy = c_api::busy_mean_us().wrapping_mul(freq) / US_PER_SECOND;
        let est = STATE.estimate.get();
        let draw = if est > 0 { est } else { freq / FIRST_ESTIMATE_PER_SECOND };
        let margin = (RF_MARGIN_US as i64).wrapping_mul(freq) / US_PER_SECOND;
        if busy > 0 && busy.wrapping_add(draw).wrapping_add(margin) > (step.wrapping_mul(4)) / 5 {
            return false;
        }
    }
    // half way to the next step's picture: the measured period when longer than the tick (this step's phase of
    // the pass stride when kept), never less than one frame interval after the step's
    let own = c_api::period_cur();
    let period = if own > 0 { own } else { c_api::period() };
    let span = if period > step { period } else { step };
    let mut offset = span / 2;
    let mut next = start.wrapping_add(span);
    let mut anchor = start;
    if c_api::rf_pacing() != Pacing::CLASSIC.value() {
        // 'even': when a render-only frame fits after this step's work, the hole to fill is that work alone; the
        // anchor is the previous gap's first render-only frame, else this step's FrameTick
        let busy = c_api::busy_mean_us().wrapping_mul(freq) / US_PER_SECOND;
        let margin = (RF_MARGIN_US as i64).wrapping_mul(freq) / US_PER_SECOND;
        let estimate = STATE.estimate.get();
        let rf_estimate = c_api::rf_estimate();
        if busy > 0
            && rf_estimate > 0
            && busy
                .wrapping_add(if estimate > 0 { estimate } else { 0 })
                .wrapping_add(rf_estimate)
                .wrapping_add(margin)
                <= span
        {
            offset = busy / 2;
            next = start.wrapping_add(busy);
            STATE.due_gap.set(STATE.due_gap.get().wrapping_add(1));
        }
        let gap_first = c_api::rf_gap_first();
        if c_api::rf_last_gap() != 0
            && gap_first > 0
            && gap_first < start
            && start.wrapping_sub(gap_first) < 2i64.wrapping_mul(c_api::rdisp_unit(step))
        {
            anchor = gap_first;
            STATE.anchor_gap.set(STATE.anchor_gap.get().wrapping_add(1));
        }
    }
    let estimate = STATE.estimate.get();
    let mut due = start.wrapping_add(if offset > interval { offset } else { interval });
    let ready = now.wrapping_add(if estimate != 0 { estimate } else { freq / FIRST_ESTIMATE_PER_SECOND });
    if due < ready {
        due = ready;
    }
    if due > next.wrapping_sub(interval / 2) {
        return false; // too close to the next picture
    }
    c_api::walk_clear();
    if c_api::walk_timing() != 0 && offset == span / 2 {
        let seen = c_api::walk_seen();
        let lag = c_api::walk_lag(1);
        let first = if seen >= start { seen } else { start.wrapping_add(lag) };
        let mid = c_api::walk_lag(0);
        let refresh = i64::from(c_api::walk_refresh());
        let cap = if refresh > 0 { c_api::rf_freq() / (2 * refresh) } else { interval / 2 };
        let shift = walk_shift(due, first, span / 2, mid, cap);
        let held = due.wrapping_add(shift);
        let capped = held > next.wrapping_sub(interval / 2);
        if c_api::walk_plan(shift, i32::from(capped)) != 0 {
            due = held;
        }
    }
    STATE.due.set(due);
    let s = due.wrapping_sub(anchor) as f64 / c_api::rdisp_unit(step) as f64;
    // C's `s < 0 ? 0 : s > 1 ? 1 : s`: clamp keeps a NaN and -0.0 as C does
    c_api::set_s(s.clamp(0.0, 1.0));
    c_api::set_present(due);
    true
}

/// Delay a midstep towards the middle of two displayed steps, up to half a refresh.
fn walk_shift(due: i64, anchor: i64, half: i64, lag: i64, cap: i64) -> i64 {
    let want = anchor.wrapping_add(half).wrapping_sub(lag);
    want.wrapping_sub(due).max(0).min(cap)
}

#[cfg(test)]
/// Synthetic timing edges from the walking clock.
mod tests {
    use super::walk_shift;

    /// Never advance a picture. Subtract its measured delay and limit extra latency.
    #[test]
    fn walking_shift_is_bounded() {
        assert_eq!(walk_shift(100, 0, 50, 0, 30), 0);
        assert_eq!(walk_shift(100, 80, 50, 10, 30), 20);
        assert_eq!(walk_shift(100, 200, 50, 0, 30), 30);
    }
}
