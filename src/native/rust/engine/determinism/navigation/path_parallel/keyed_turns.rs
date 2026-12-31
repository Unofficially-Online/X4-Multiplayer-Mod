//! Keyed turns (native_gate_path_keyed = P): X4 gives the first N agents of a batch from its cursor the full
//! update, so which ships moved depended on every ship before them; one ship made or lost on one PC moved
//! every later turn. With P an agent of a kind 1 batch (the far ships) with a portable key gets the full
//! update in the steps where step % P == mix(key) % P, the key its formation leader's when the leader is in
//! the pass; any other agent every step. No cursor moves; a group's tasks and the command lists go in key
//! order (C: ppar_rank_cmp, ppar_alt_now, ppar_period, ppar_keyed_cheap, ppar_by_key).
use x4::lockstep;

use super::state::STATE;
use super::tables_make::{id, set_task_next, task_next};
use super::types::Rank;
use crate::perf::pipe_path::early;

/// The splice's order of two ranks: by key, no key (0) last, then by task.
pub fn rank_order(x: &Rank, y: &Rank) -> i32 {
    let p = x.id.wrapping_sub(1);
    let q = y.id.wrapping_sub(1);
    if p != q {
        if p < q { -1 } else { 1 }
    } else if x.task < y.task {
        -1
    } else {
        i32::from(x.task > y.task)
    }
}

/// The keyed test's alternative of this step (0 when none is armed).
pub fn alt_now() -> u32 {
    let alts = STATE.alts.get();
    if alts == 0 {
        return 0;
    }
    (early::tick() / u64::from(STATE.alt_every.get()) % u64::from(alts)) as u32
}

/// This step's period: the alternative's, or the armed P.
pub fn period() -> u32 {
    if STATE.alts.get() != 0 { STATE.alt.at(alt_now() as usize) } else { STATE.keyed.get() }
}

/// Fast remainder `val % period`, specializing hot session periods to avoid slow hardware `div`.
#[inline]
fn rem_period(val: u64, period: u64) -> u64 {
    match period {
        2 => val & 1,
        3 => val % 3,
        4 => val & 3,
        5 => val % 5,
        8 => val & 7,
        10 => val % 10,
        12 => val % 12,
        16 => val & 15,
        _ => val % period,
    }
}

/// 1: this step is not the agent's turn (it stays cheap); caller hoists `now` and `tick_turn = tick % now`.
#[inline]
pub fn keyed_cheap_fast(id: u64, flag: u8, now: u64, tick_turn: u64) -> u8 {
    u8::from(flag != 0 && id != 0 && rem_period(lockstep::mix(id), now) != tick_turn)
}

/// 1: this step is not the agent's turn (it stays cheap); `flag`: X4 made it cheap.
pub fn keyed_cheap(id: u64, flag: u8) -> u8 {
    let now = u64::from(STATE.now.get());
    keyed_cheap_fast(id, flag, now, rem_period(early::tick(), now))
}

/// Task `a`'s key sorts before task `b`'s (no key last): C's `ppar_ids[a] - 1 < ppar_ids[b] - 1`.
fn key_before(a: u32, b: u32) -> bool {
    id(a).wrapping_sub(1) < id(b).wrapping_sub(1)
}

/// A group's tasks from `head` in the order of their keys (no key: last, in task order): a merge sort of the
/// links, on the group's own thread. Returns the new first.
pub fn by_key(mut head: u32) -> u32 {
    let mut run = 1u32;
    loop {
        let (mut p, mut out, mut tail, mut merges) = (head, u32::MAX, u32::MAX, 0u32);
        while p != u32::MAX {
            let (mut q, mut np, mut nq) = (p, 0u32, run);
            merges += 1;
            while np < run && q != u32::MAX {
                np += 1;
                q = task_next(q);
            }
            while np != 0 || (nq != 0 && q != u32::MAX) {
                let e;
                if np == 0 || (nq != 0 && q != u32::MAX && key_before(q, p)) {
                    e = q;
                    q = task_next(q);
                    nq -= 1;
                } else {
                    e = p;
                    p = task_next(p);
                    np -= 1;
                }
                if tail == u32::MAX {
                    out = e;
                } else {
                    set_task_next(tail, e);
                }
                tail = e;
            }
            p = q;
        }
        if tail != u32::MAX {
            set_task_next(tail, u32::MAX);
        }
        if merges <= 1 {
            return out;
        }
        head = out;
        run = run.wrapping_mul(2);
    }
}

#[cfg(test)]
mod tests {
    use x4::lockstep;

    use super::keyed_cheap_fast;

    /// Fast constant-period specialization matches `% period` bit-for-bit across all periods `1..=48`.
    #[test]
    fn keyed_cheap_fast_matches_generic_modulo() {
        for period in 1u64..=48 {
            for tick in 0u64..32 {
                let tick_turn = tick % period;
                for id in [0u64, 1, 7, 42, 0x1234_5678_9abc_def0, u64::MAX] {
                    for flag in [0u8, 1] {
                        let expected =
                            u8::from(flag != 0 && id != 0 && lockstep::mix(id) % period != tick % period);
                        assert_eq!(keyed_cheap_fast(id, flag, period, tick_turn), expected);
                    }
                }
            }
        }
    }
}
