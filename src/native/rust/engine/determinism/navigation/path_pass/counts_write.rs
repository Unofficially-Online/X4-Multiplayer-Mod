//! Step 5 on every thread of the pass: each agent's path point count into the bank written this frame, after every
//! update (C: ppass_count_of, ppass_bank, ppass_tail_range).
use core::mem::offset_of;

use x4::data::pathing_manager;
use x4::guard::{self, Filter};
use x4::{Address, image, mem};

use super::c_api;
use super::state::STATE;
use super::types::{COUNT_AT, ENTRY, PATH_FIRST, PATH_FIRST_END, PATH_SECOND, PATH_SECOND_END, STRIDE, Task};
use crate::perf::pipe_far::{self, third};
use crate::perf::v3_register::{self, carry};

/// How far ahead the counts' loop prefetches, in tasks (C's literal 8).
const LOOK: u32 = 8;

/// The agent's path points: the entries of its two path vectors.
pub fn count_of(agent: Address) -> u64 {
    let b0 = agent.offset(PATH_FIRST).load_plain::<i64>();
    let e0 = agent.offset(PATH_FIRST_END).load_plain::<i64>();
    let b1 = agent.offset(PATH_SECOND).load_plain::<i64>();
    let e1 = agent.offset(PATH_SECOND_END).load_plain::<i64>();
    let entry = i64::from(ENTRY);
    (e0.wrapping_sub(b0) / entry).wrapping_add(e1.wrapping_sub(b1) / entry) as u64
}

/// The bank written this frame (or the test's).
pub fn bank() -> u32 {
    let test = STATE.tests.bank.get();
    if test.is_null() {
        image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_WRITE)
    } else {
        Address::new(test as usize).load_plain::<u32>()
    }
}

/// The byte offset of the path point count in the bank `bank` of an agent.
pub fn count_offset(bank: u32) -> usize {
    bank as usize * STRIDE as usize + COUNT_AT
}

/// The agent of task `i` using hoisted `tasks_base`.
#[inline]
fn agent_at(tasks_base: Address, i: u32) -> Address {
    Address::new(
        tasks_base.offset(i as usize * size_of::<Task>() + offset_of!(Task, agent)).load_plain::<usize>(),
    )
}

/// The batch of task `i`.
#[inline]
fn batch_at(tasks_base: Address, i: u32) -> usize {
    usize::from(
        tasks_base.offset(i as usize * size_of::<Task>() + offset_of!(Task, batch)).load_plain::<u16>(),
    )
}

/// The counts of visits `lo..hi` written; false when one faulted (the rest not written).
pub fn tail_range(lo: u32, hi: u32) -> bool {
    guard::catch(Filter::Any, || {
        let tasks_base = c_api::tasks_table();
        let at = count_offset(bank());
        let every = pipe_far::pass_mode() == 0;
        // X4MP_PIPE_FAR_THIRD: a far ship's visit is written into both banks
        let third = third::jobs();
        let written = bank();
        let mut both = 0;
        let order = carry::tail_order();
        for s in lo..hi {
            if s + LOOK < hi {
                let ahead = agent_at(tasks_base, v3_register::task_of(order, s + LOOK));
                mem::prefetch(ahead.offset(PATH_FIRST));
                mem::prefetch(ahead.offset(at));
                if third.is_some() {
                    third::lines(ahead);
                }
            }
            let i = v3_register::task_of(order, s);
            let agent = agent_at(tasks_base, i);
            let count = count_of(agent);
            // X4MP_PIPE_FAR: a ship's line is not taken from the other cores to write what it holds
            if every || agent.offset(at).load_plain::<u64>() != count {
                agent.offset(at).store_plain::<u64>(count);
            }
            if let Some(jobs) = &third
                && jobs.far.get(batch_at(tasks_base, i)).is_some_and(|&far| far)
            {
                third::both_banks(agent, written);
                both += 1;
            }
        }
        if both != 0 {
            third::wrote(both);
        }
    })
    .is_ok()
}
