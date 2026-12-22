//! The pathing join's timing (measurement only, QPC): the MoveWorker's work before the release, the wait, the work
//! after; inside the wait the head, span and tail of the pathing thread's batches; the pre and post parts.
use x4::{c::LargeInteger, gate, os};

use super::state::STATE;
use super::types::{POST_PARTS, PRE_PARTS};

/// Microseconds from QPC `from` to `to` (0 when backwards or without a frequency; C's travel_qpc_us, the frequency
/// queried once).
pub fn count_us(from: u64, to: u64) -> u64 {
    if STATE.qpc_frequency.get() == 0 {
        STATE.qpc_frequency.set(os::performance_frequency());
    }
    let frequency = STATE.qpc_frequency.get();
    if frequency != 0 && to >= from { (to - from).wrapping_mul(1_000_000) / frequency as u64 } else { 0 }
}

/// One join's stamps (path_release): before the release, after the wait, at the end of its post work; the pass's
/// head, span and tail too when this tick's batches lie inside the wait.
pub fn count_join(entered: u64, released: u64, joined: u64, left: u64) {
    STATE.rel_pre_us.set(count_us(entered, released));
    STATE.rel_wait_us.set(count_us(released, joined));
    crate::perf::background::release(STATE.rel_wait_us.get());
    STATE.rel_post_us.set(count_us(joined, left));
    if left >= entered {
        crate::perf::step_breakdown::record_phase_qpc(
            crate::perf::step_breakdown::Phase::Path,
            left.wrapping_sub(entered),
        );
    }
    crate::perf::step_breakdown::begin_move_at(left);
    STATE.sum_pre_us.set(STATE.sum_pre_us.get().wrapping_add(STATE.rel_pre_us.get()));
    STATE.sum_wait_us.set(STATE.sum_wait_us.get().wrapping_add(STATE.rel_wait_us.get()));
    STATE.sum_post_us.set(STATE.sum_post_us.get().wrapping_add(STATE.rel_post_us.get()));
    let first = STATE.first_qpc.get();
    let last = STATE.last_qpc.get();
    if STATE.tick.get() == gate::tick() && first >= released && last >= first && joined >= last {
        STATE.head_us.set(count_us(released, first));
        STATE.span_us.set(count_us(first, last));
        STATE.tail_us.set(count_us(last, joined));
        STATE.sum_head_us.set(STATE.sum_head_us.get().wrapping_add(STATE.head_us.get()));
        STATE.sum_span_us.set(STATE.sum_span_us.get().wrapping_add(STATE.span_us.get()));
        STATE.sum_tail_us.set(STATE.sum_tail_us.get().wrapping_add(STATE.tail_us.get()));
        STATE.sum_pass_us.set(STATE.sum_pass_us.get().wrapping_add(STATE.last_us.get()));
    }
}

/// The time between stamps i and i + 1 (0 when either is unset).
fn part_us(at: &[LargeInteger], i: usize) -> u64 {
    if at[i].0 != 0 && at[i + 1].0 != 0 { count_us(at[i].0 as u64, at[i + 1].0 as u64) } else { 0 }
}

/// The post-join parts from POST_PARTS + 1 stamps: the last values and their sums.
pub fn count_post(at: &[LargeInteger]) {
    for i in 0..POST_PARTS {
        let us = part_us(at, i);
        STATE.last_post_part_us.set_at(i, us);
        STATE.sum_post_part_us.set_at(i, STATE.sum_post_part_us.at(i).wrapping_add(us));
    }
}

/// The pre-release parts from PRE_PARTS + 1 stamps: the last values and their sums.
pub fn count_pre(at: &[LargeInteger]) {
    for i in 0..PRE_PARTS {
        let us = part_us(at, i);
        STATE.last_pre_part_us.set_at(i, us);
        STATE.sum_pre_part_us.set_at(i, STATE.sum_pre_part_us.at(i).wrapping_add(us));
    }
}
