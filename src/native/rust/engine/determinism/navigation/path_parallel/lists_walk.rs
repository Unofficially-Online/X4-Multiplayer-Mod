//! Step 1 of the walk, on the pathing thread before any helper is queued (C: ppar_walk_lists): every batch's
//! agents in UpdateBatch's visit order. From the cursor (+0x18), the sentinel (+0x10) skipped, for the member
//! count (+8); a node's next at +8, its agent at +0x10. N full updates, then cheap (a kind 1 batch: never
//! before index 0x65); the cursor goes to the agent after the one where the rule turned. The lists are walked
//! one node of every batch per round, so the batches' cache misses overlap.
use x4::data::{pathing_batch, pathing_list_node};
use x4::guard::{self, Filter};
use x4::mem::prefetch;
use x4::{Address, gate, lockstep, os};

use super::c_api;
use super::keyed_turns::period;
use super::state::{STATE, stage_set};
use super::tables_make::us;
use super::types::{KIND1_KEPT, List, MAX_BATCHES, MAX_TASKS, TRAVEL_DOMAIN, Task};

/// A list node's next.
pub(super) const NODE_NEXT: usize = 8;
/// A batch's member count.
pub(super) const BATCH_MEMBERS: usize = 8;
/// UpdateBatch's full updates when path_budget gives none.
const FULL_DEFAULT: u64 = 100;

/// The node after `node` in a batch's ring, the sentinel skipped.
fn after(node: usize, sentinel: usize) -> usize {
    let next = Address::new(node).offset(NODE_NEXT).load_plain::<usize>();
    if next == sentinel { Address::new(sentinel).offset(NODE_NEXT).load_plain::<usize>() } else { next }
}

/// The batches' heads laid out (first task, count, start node, chain); false when one does not fit the
/// tables.
fn heads(node_of: &mut [usize], sentinel_of: &mut [usize]) -> (bool, u32) {
    let mut t = 0u32;
    for b in 0..STATE.pass_batches.get() as usize {
        let mut j = STATE.jobs.at(b);
        let batch = Address::new(j.batch);
        let members = batch.offset(BATCH_MEMBERS).load_plain::<u64>();
        let sentinel = batch.offset(pathing_batch::proposed::SENTINEL).load_plain::<usize>();
        let mut node = batch.offset(pathing_batch::RESUME_NODE).load_plain::<usize>();
        if sentinel == 0 || members > MAX_TASKS as u64 || u64::from(t) + members > MAX_TASKS as u64 {
            stage_set(c"walk_size");
            return (false, t);
        }
        if node == sentinel {
            node = Address::new(sentinel).offset(NODE_NEXT).load_plain::<usize>();
        }
        j.start = node;
        j.first = t;
        j.count = members as u32;
        j.cursor_after = 0;
        j.unmapped_first = u32::MAX;
        j.members = members;
        j.chain = lockstep::seed(TRAVEL_DOMAIN, gate::tick(), u64::from(j.ordinal), 0, 0, 0);
        STATE.jobs.set_at(b, j);
        node_of[b] = node;
        sentinel_of[b] = sentinel;
        t += members as u32;
    }
    (true, t)
}

/// One node of every active batch per round into the tasks, compacting exhausted batches out in order.
fn rounds(node_of: &mut [usize], sentinel_of: &[usize]) -> bool {
    let n_full = match c_api::pbud_n() {
        0 => FULL_DEFAULT,
        n => u64::from(n),
    };
    let batches = STATE.pass_batches.get() as usize;
    let now = STATE.now.get();
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let mut first_of = [0u32; MAX_BATCHES];
    let mut count_of = [0u32; MAX_BATCHES];
    let mut kind_of = [0u8; MAX_BATCHES];
    let mut active = [0usize; MAX_BATCHES];
    let mut active_len = 0usize;
    for b in 0..batches {
        let j = STATE.jobs.at(b);
        first_of[b] = j.first;
        count_of[b] = j.count;
        kind_of[b] = Address::new(j.batch).load_plain::<u8>();
        if j.count != 0 {
            active[active_len] = b;
            active_len += 1;
        }
    }
    let mut cheap_of = [0u8; MAX_BATCHES];
    let mut i = 0u32;
    while active_len != 0 {
        let mut next_len = 0usize;
        for a in 0..active_len {
            let b = active[a];
            let sentinel = sentinel_of[b];
            let mut node = node_of[b];
            if node == sentinel {
                node = Address::new(sentinel).offset(NODE_NEXT).load_plain::<usize>();
            }
            let agent = if node == 0 {
                0
            } else {
                Address::new(node).offset(pathing_list_node::proposed::AGENT).load_plain::<usize>()
            };
            if node == 0 || node == sentinel || agent == 0 {
                stage_set(c"walk");
                return false;
            }
            let at = first_of[b] + i;
            let cheap = cheap_of[b];
            tasks_base.offset(at as usize * size_of::<Task>()).store_plain(Task {
                agent,
                node,
                list: List { head: 0, size: 0 },
                next: u32::MAX,
                batch: b as u16,
                cheap,
                mapped: 0,
            });
            let next = after(node, sentinel);
            if now == 0
                && cheap == 0
                && (kind_of[b] == 0 || i > KIND1_KEPT)
                && u64::from(i) >= n_full.wrapping_sub(1)
            {
                cheap_of[b] = 1;
                let mut j = STATE.jobs.at(b);
                j.cursor_after = next;
                STATE.jobs.set_at(b, j);
            }
            node_of[b] = next;
            if i + 1 < count_of[b] {
                prefetch(Address::new(next));
                active[next_len] = b;
                next_len += 1;
            }
        }
        active_len = next_len;
        i += 1;
    }
    true
}

/// The lists walked into the tasks (C's `__try`: a fault is a failure "walk_fault"); false when the pass
/// cannot be laid out.
pub fn walk_lists() -> bool {
    let q0 = os::performance_counter();
    let walked = guard::catch(Filter::Any, || {
        let mut node_of = [0usize; MAX_BATCHES];
        let mut sentinel_of = [0usize; MAX_BATCHES];
        let (ok, t) = heads(&mut node_of, &mut sentinel_of);
        STATE.now.set(period());
        (ok && rounds(&mut node_of, &sentinel_of), t)
    });
    let t = match walked {
        Ok((true, t)) => t,
        Ok((false, _)) => return false,
        Err(_) => {
            stage_set(c"walk_fault");
            return false;
        }
    };
    STATE.ntasks.set(t);
    let q1 = os::performance_counter();
    let timings = &STATE.timings;
    timings.last_lists_us.set(us(q0, q1));
    timings.sum_lists_us.set(timings.sum_lists_us.get().wrapping_add(timings.last_lists_us.get()));
    true
}
