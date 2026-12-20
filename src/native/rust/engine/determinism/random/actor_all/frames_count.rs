//! The gate boundary's fold: every shard's tallies summed into the totals and the frame's change.
use x4::Ordering;

use super::state::STATE;
use super::types::{field::FIELDS, path::PATHS};

/// Is the all-ship keying armed (C's actor_all_on; read by the neighbours' hooks).
pub fn armed() -> bool {
    STATE.armed.load(Ordering::SeqCst) != 0
}

/// Fold frame `tick` (main thread at the gate boundary; MoveWorker and pathing joined).
pub fn frame_count(tick: u64) {
    if !armed() {
        return;
    }
    core::sync::atomic::fence(Ordering::SeqCst);
    let mut sums = [[0u64; FIELDS]; PATHS];
    for shard in &STATE.shards {
        for (p, row) in sums.iter_mut().enumerate() {
            for (f, sum) in row.iter_mut().enumerate() {
                *sum = sum.wrapping_add(shard.v[p][f].load(Ordering::Relaxed));
            }
        }
    }
    let total = STATE.total.get();
    let mut delta = [[0u64; FIELDS]; PATHS];
    for p in 0..PATHS {
        for f in 0..FIELDS {
            delta[p][f] = sums[p][f].wrapping_sub(total[p][f]);
        }
    }
    STATE.frame_delta.set(delta);
    STATE.total.set(sums);
    STATE.frame_tick.set(tick);
    STATE.frames.bump();
}
