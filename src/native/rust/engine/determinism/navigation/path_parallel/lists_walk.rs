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

/// Compact hot cursor for one active batch in `rounds()` (avoids 6 parallel stack arrays and indirection).
#[derive(Clone, Copy)]
struct BatchCursor {
    /// Current node in the batch's ring.
    node: usize,
    /// Batch sentinel node address.
    sentinel: usize,
    /// First real node after the sentinel (hoisted once in `heads()`).
    sentinel_next: usize,
    /// Next task write slot (`first + i`).
    at: u32,
    /// Remaining nodes to walk in this batch.
    rem: u32,
    /// Batch index (`0..MAX_BATCHES`).
    batch: u16,
    /// Batch kind byte (`0` or `1`).
    kind: u8,
    /// Current cheap flag (`0` full, `1` cheap; only used when `now == 0`).
    cheap: u8,
}

impl BatchCursor {
    const EMPTY: Self =
        Self { node: 0, sentinel: 0, sentinel_next: 0, at: 0, rem: 0, batch: 0, kind: 0, cheap: 0 };
}

/// The batches' heads laid out (first task, count, start node, chain) and compact active cursors built;
/// false when one does not fit the tables.
fn heads(cursors: &mut [BatchCursor; MAX_BATCHES]) -> (bool, u32, usize) {
    let tick = gate::tick();
    let mut t = 0u32;
    let mut active_len = 0usize;
    for b in 0..STATE.pass_batches.get() as usize {
        let mut j = STATE.jobs.at(b);
        let batch = Address::new(j.batch);
        let members = batch.offset(BATCH_MEMBERS).load_plain::<u64>();
        let sentinel = batch.offset(pathing_batch::proposed::SENTINEL).load_plain::<usize>();
        let mut node = batch.offset(pathing_batch::RESUME_NODE).load_plain::<usize>();
        if sentinel == 0 || members > MAX_TASKS as u64 || u64::from(t) + members > MAX_TASKS as u64 {
            stage_set(c"walk_size");
            return (false, t, 0);
        }
        let sentinel_next = Address::new(sentinel).offset(NODE_NEXT).load_plain::<usize>();
        if node == sentinel {
            node = sentinel_next;
        }
        j.start = node;
        j.first = t;
        j.count = members as u32;
        j.cursor_after = 0;
        j.unmapped_first = u32::MAX;
        j.members = members;
        j.chain = lockstep::seed(TRAVEL_DOMAIN, tick, u64::from(j.ordinal), 0, 0, 0);
        STATE.jobs.set_at(b, j);
        if members != 0 {
            if node != 0 {
                prefetch(Address::new(node));
            }
            cursors[active_len] = BatchCursor {
                node,
                sentinel,
                sentinel_next,
                at: t,
                rem: members as u32,
                batch: b as u16,
                kind: batch.load_plain::<u8>(),
                cheap: 0,
            };
            active_len += 1;
        }
        t += members as u32;
    }
    (true, t, active_len)
}

/// One node of every active batch per round into the tasks, compacting exhausted batches out in order.
fn rounds(cursors: &mut [BatchCursor; MAX_BATCHES], mut active_len: usize) -> bool {
    let now = STATE.now.get();
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    if now != 0 {
        // Keyed-turns hot path (100% of MP ticks): `cheap` is decided in `leaders_and_turns`, never here.
        while active_len != 0 {
            let mut next_len = 0usize;
            for a in 0..active_len {
                let mut cur = cursors[a];
                let node = cur.node;
                let agent = if node == 0 {
                    0
                } else {
                    Address::new(node).offset(pathing_list_node::proposed::AGENT).load_plain::<usize>()
                };
                if node == 0 || node == cur.sentinel || agent == 0 {
                    stage_set(c"walk");
                    return false;
                }
                tasks_base.offset(cur.at as usize * size_of::<Task>()).store_plain(Task {
                    agent,
                    node,
                    list: List { head: 0, size: 0 },
                    next: u32::MAX,
                    batch: cur.batch,
                    cheap: 0,
                    mapped: 0,
                });
                let rem = cur.rem - 1;
                if rem != 0 {
                    let raw_next = Address::new(node).offset(NODE_NEXT).load_plain::<usize>();
                    let next = if raw_next == cur.sentinel { cur.sentinel_next } else { raw_next };
                    prefetch(Address::new(next));
                    cur.node = next;
                    cur.at += 1;
                    cur.rem = rem;
                    cursors[next_len] = cur;
                    next_len += 1;
                }
            }
            active_len = next_len;
        }
        return true;
    }
    let n_full = match c_api::pbud_n() {
        0 => FULL_DEFAULT,
        n => u64::from(n),
    };
    let mut i = 0u32;
    while active_len != 0 {
        let mut next_len = 0usize;
        for a in 0..active_len {
            let mut cur = cursors[a];
            let node = cur.node;
            let agent = if node == 0 {
                0
            } else {
                Address::new(node).offset(pathing_list_node::proposed::AGENT).load_plain::<usize>()
            };
            if node == 0 || node == cur.sentinel || agent == 0 {
                stage_set(c"walk");
                return false;
            }
            let cheap = cur.cheap;
            tasks_base.offset(cur.at as usize * size_of::<Task>()).store_plain(Task {
                agent,
                node,
                list: List { head: 0, size: 0 },
                next: u32::MAX,
                batch: cur.batch,
                cheap,
                mapped: 0,
            });
            let raw_next = Address::new(node).offset(NODE_NEXT).load_plain::<usize>();
            let next = if raw_next == cur.sentinel { cur.sentinel_next } else { raw_next };
            if cheap == 0 && (cur.kind == 0 || i > KIND1_KEPT) && u64::from(i) >= n_full.wrapping_sub(1) {
                cur.cheap = 1;
                let b = usize::from(cur.batch);
                let mut j = STATE.jobs.at(b);
                j.cursor_after = next;
                STATE.jobs.set_at(b, j);
            }
            let rem = cur.rem - 1;
            if rem != 0 {
                prefetch(Address::new(next));
                cur.node = next;
                cur.at += 1;
                cur.rem = rem;
                cursors[next_len] = cur;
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
        let mut cursors = [BatchCursor::EMPTY; MAX_BATCHES];
        let (ok, t, active_len) = heads(&mut cursors);
        STATE.now.set(period());
        (ok && rounds(&mut cursors, active_len), t)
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
