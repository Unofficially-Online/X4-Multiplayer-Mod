//! Step 1 of the walk, on the pathing thread before any helper is queued (C: ppar_walk_lists): every batch's
//! agents in UpdateBatch's visit order. From the cursor (+0x18), the sentinel (+0x10) skipped, for the member
//! count (+8); a node's next at +8, its agent at +0x10. N full updates, then cheap (a kind 1 batch: never
//! before index 0x65); the cursor goes to the agent after the one where the rule turned. The lists are walked
//! one node of every batch per round, so the batches' cache misses overlap.
use x4::data::{pathing_batch, pathing_list_node};
use x4::guard::{self, Filter};
use x4::mem::prefetch;
use x4::{Address, Cell, Ordering, lockstep, os};

use super::c_api;
use super::keyed_turns::period;
use super::sleep;
use super::state::{STATE, stage_set};
use super::tables_make::{TOKEN_AUX, token_index, us};
use super::types::{KIND1_KEPT, List, MAX_BATCHES, MAX_TASKS, TRAVEL_DOMAIN, Task};
use crate::perf::pipe_path::early;

/// A list node's next.
pub(super) const NODE_NEXT: usize = 8;
/// A batch's member count.
pub(super) const BATCH_MEMBERS: usize = 8;
/// UpdateBatch's full updates when path_budget gives none.
const FULL_DEFAULT: u64 = 100;

/// Compact hot cursor for one active batch in `rounds()` (mutated in place to avoid 40-byte copies).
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
    /// Empty cursor placeholder.
    const EMPTY: Self =
        Self { node: 0, sentinel: 0, sentinel_next: 0, at: 0, rem: 0, batch: 0, kind: 0, cheap: 0 };
}

/// Active batch cursors published for helper-overlapped parallel `walk_lists` (written once before `walk_ready`).
static PAR_CURSORS: Cell<[BatchCursor; MAX_BATCHES]> = Cell::new([BatchCursor::EMPTY; MAX_BATCHES]);

/// Walk one single batch cursor tightly to completion (keyed-turns hot path: `now != 0`), overlapping `next`
/// node prefetch with each 40-byte `Task` store.
#[inline]
fn walk_single_batch_keyed(tasks_base: Address, cur: BatchCursor) -> bool {
    let mut node = cur.node;
    let sentinel = cur.sentinel;
    let sentinel_next = cur.sentinel_next;
    let mut at = cur.at as usize;
    let mut rem = cur.rem;
    let batch = cur.batch;
    while rem != 0 {
        if node == 0 || node == sentinel {
            return false;
        }
        let node_addr = Address::new(node);
        let raw_next = node_addr.offset(NODE_NEXT).load_plain::<usize>();
        let next = if raw_next == sentinel { sentinel_next } else { raw_next };
        rem -= 1;
        if rem != 0 {
            prefetch(Address::new(next));
        }
        let agent = node_addr.offset(pathing_list_node::proposed::AGENT).load_plain::<usize>();
        if agent == 0 {
            return false;
        }
        tasks_base.offset(at * size_of::<Task>()).store_plain(Task {
            agent,
            node,
            list: List { head: 0, size: 0 },
            next: u32::MAX,
            batch,
            cheap: 0,
            mapped: 0,
        });
        node = next;
        at += 1;
    }
    true
}

/// The batches' heads laid out (first task, count, start node, chain) and compact active cursors built;
/// unguarded core for unit tests and microbenchmarks.
#[cfg(test)]
pub(super) fn heads_and_rounds_unguarded(tick: u64) -> Option<u32> {
    let mut cursors = [BatchCursor::EMPTY; MAX_BATCHES];
    let (ok, t, active_len) = heads_with_tick(&mut cursors, tick);
    STATE.now.set(period());
    (ok && rounds(&mut cursors, active_len)).then_some(t)
}

/// The batches' heads laid out (first task, count, start node, chain) and compact active cursors built;
/// false when one does not fit the tables.
fn heads(cursors: &mut [BatchCursor]) -> (bool, u32, usize) {
    heads_with_tick(cursors, early::tick())
}

/// Inner implementation of `heads` parameterized by `tick` for unit tests.
fn heads_with_tick(cursors: &mut [BatchCursor], tick: u64) -> (bool, u32, usize) {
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

/// One node of every active batch per round into the tasks, mutating cursors in place and compacting only on
/// batch exhaustion, with a tight unrolled tail when one long batch remains.
fn rounds(cursors: &mut [BatchCursor; MAX_BATCHES], mut active_len: usize) -> bool {
    let now = STATE.now.get();
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    if now != 0 {
        // Keyed-turns hot path (100% of MP ticks): `cheap` is decided in `leaders_and_turns`, never here.
        while active_len > 1 {
            let mut next_len = 0usize;
            for a in 0..active_len {
                let node = cursors[a].node;
                let sentinel = cursors[a].sentinel;
                if node == 0 || node == sentinel {
                    stage_set(c"walk");
                    return false;
                }
                let node_addr = Address::new(node);
                let rem = cursors[a].rem - 1;
                let next = if rem != 0 {
                    let raw_next = node_addr.offset(NODE_NEXT).load_plain::<usize>();
                    let nxt = if raw_next == sentinel { cursors[a].sentinel_next } else { raw_next };
                    prefetch(Address::new(nxt));
                    nxt
                } else {
                    0
                };
                let agent = node_addr.offset(pathing_list_node::proposed::AGENT).load_plain::<usize>();
                if agent == 0 {
                    stage_set(c"walk");
                    return false;
                }
                let at = cursors[a].at;
                tasks_base.offset(at as usize * size_of::<Task>()).store_plain(Task {
                    agent,
                    node,
                    list: List { head: 0, size: 0 },
                    next: u32::MAX,
                    batch: cursors[a].batch,
                    cheap: 0,
                    mapped: 0,
                });
                if rem != 0 {
                    cursors[a].node = next;
                    cursors[a].at = at + 1;
                    cursors[a].rem = rem;
                    if next_len != a {
                        cursors[next_len] = cursors[a];
                    }
                    next_len += 1;
                }
            }
            active_len = next_len;
        }
        if active_len == 1 && !walk_single_batch_keyed(tasks_base, cursors[0]) {
            stage_set(c"walk");
            return false;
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
            let node = cursors[a].node;
            let sentinel = cursors[a].sentinel;
            if node == 0 || node == sentinel {
                stage_set(c"walk");
                return false;
            }
            let node_addr = Address::new(node);
            let raw_next = node_addr.offset(NODE_NEXT).load_plain::<usize>();
            let next = if raw_next == sentinel { cursors[a].sentinel_next } else { raw_next };
            let rem = cursors[a].rem - 1;
            if rem != 0 {
                prefetch(Address::new(next));
            }
            let agent = node_addr.offset(pathing_list_node::proposed::AGENT).load_plain::<usize>();
            if agent == 0 {
                stage_set(c"walk");
                return false;
            }
            let cheap = cursors[a].cheap;
            let at = cursors[a].at;
            let batch = cursors[a].batch;
            tasks_base.offset(at as usize * size_of::<Task>()).store_plain(Task {
                agent,
                node,
                list: List { head: 0, size: 0 },
                next: u32::MAX,
                batch,
                cheap,
                mapped: 0,
            });
            if cheap == 0
                && (cursors[a].kind == 0 || i > KIND1_KEPT)
                && u64::from(i) >= n_full.wrapping_sub(1)
            {
                cursors[a].cheap = 1;
                let b = usize::from(batch);
                let mut j = STATE.jobs.at(b);
                j.cursor_after = next;
                STATE.jobs.set_at(b, j);
            }
            if rem != 0 {
                cursors[a].node = next;
                cursors[a].at = at + 1;
                cursors[a].rem = rem;
                if next_len != a {
                    cursors[next_len] = cursors[a];
                }
                next_len += 1;
            }
        }
        active_len = next_len;
        i += 1;
    }
    true
}

/// Lay out all batch heads and populate `PAR_CURSORS` for helper-overlapped parallel list walking (`now != 0`).
/// Returns `Some((ntasks, active_len))` on success, `None` on size error or fault.
pub fn walk_lists_prepare_parallel() -> Option<(u32, usize)> {
    let mut active_len = 0usize;
    let res = guard::catch(Filter::Any, || {
        let mut ok = false;
        let mut t = 0u32;
        PAR_CURSORS.with_mut(|cursors| {
            let (h_ok, ht, alen) = heads(cursors);
            ok = h_ok;
            t = ht;
            active_len = alen;
        });
        STATE.now.set(period());
        (ok, t)
    });
    match res {
        Ok((true, t)) => {
            STATE.ntasks.set(t);
            Some((t, active_len))
        }
        Ok((false, _)) => None,
        Err(_) => {
            stage_set(c"walk_fault");
            None
        }
    }
}

/// Publish helper-overlapped parallel batch walking for token `t` before queueing helpers.
pub fn begin_parallel_walk(t: Address, active_len: usize) {
    let Some(idx) = token_index(t) else {
        return;
    };
    let aux = &TOKEN_AUX[idx];
    aux.walk_next.store(0, Ordering::Relaxed);
    aux.walk_done.store(0, Ordering::Relaxed);
    aux.walk_ok.store(1, Ordering::Relaxed);
    aux.walk_total.store(active_len as u32, Ordering::Relaxed);
    aux.walk_ready.store(1, Ordering::Release);
}

/// Steal and walk remaining batches for token `t` (safe for helpers and pathing thread concurrently).
pub fn help_walk_lists(t: Address) -> bool {
    let Some(idx) = token_index(t) else {
        return false;
    };
    let aux = &TOKEN_AUX[idx];
    if aux.walk_ready.load(Ordering::Acquire) == 0 {
        return false;
    }
    let total = aux.walk_total.load(Ordering::Relaxed);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let mut did = false;
    loop {
        let b = aux.walk_next.fetch_add(1, Ordering::Relaxed);
        if b >= total {
            break;
        }
        let cur = PAR_CURSORS.at(b as usize);
        let ok = guard::catch(Filter::Any, || walk_single_batch_keyed(tasks_base, cur)).unwrap_or(false);
        if !ok {
            aux.walk_ok.store(0, Ordering::Relaxed);
        }
        aux.walk_done.fetch_add(1, Ordering::Release);
        did = true;
    }
    did
}

/// Drain and join parallel batch walking on the pathing thread, recording `lists_us`.
pub fn finish_parallel_walk(t: Address, q0: i64) -> bool {
    let Some(idx) = token_index(t) else {
        return false;
    };
    let aux = &TOKEN_AUX[idx];
    let _ = help_walk_lists(t);
    let total = aux.walk_total.load(Ordering::Relaxed);
    sleep::joined(|| aux.walk_done.load(Ordering::Acquire) >= total);
    let ok = aux.walk_ok.load(Ordering::Acquire) != 0;
    aux.walk_ready.store(0, Ordering::Release);
    if !ok {
        stage_set(c"walk");
        return false;
    }
    let q1 = os::performance_counter();
    let timings = &STATE.timings;
    timings.last_lists_us.set(us(q0, q1));
    timings.sum_lists_us.set(timings.sum_lists_us.get().wrapping_add(timings.last_lists_us.get()));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Prove parallel per-batch `walk_single_batch_keyed` writes bit-for-bit identical `Task` arrays to
    /// serial `rounds`, and benchmark 8-thread parallel `lists_walk` on 10,000 shuffled list nodes.
    #[test]
    fn ws_b_bench_lists_walk_parallel_10k() {
        extern crate std;
        use std::sync::atomic::{AtomicUsize, Ordering as StdOrd};
        use std::thread;
        use std::vec;
        use std::vec::Vec;
        use x4::data::pathing_batch;

        use super::super::tables_make::tables;
        use super::super::types::{JOB_EMPTY, Task};

        let _state_guard = super::super::state::lock_state();
        assert!(tables());
        let batch_sizes: [usize; 16] =
            [2500, 2000, 1100, 850, 700, 600, 500, 400, 300, 250, 200, 180, 150, 120, 100, 50];
        let total: usize = batch_sizes.iter().sum();

        let mut node_pool: Vec<[usize; 3]> = vec![[0usize; 3]; total + batch_sizes.len()];
        let batch_hdrs: Vec<[u64; 8]> = vec![[0u64; 8]; batch_sizes.len()];
        let fake_agents: Vec<[u64; 4]> = vec![[0u64; 4]; total];
        let mut perm: Vec<usize> = (batch_sizes.len()..total + batch_sizes.len()).collect();
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        for i in (1..perm.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((rng >> 33) as usize) % (i + 1);
            perm.swap(i, j);
        }
        let node_base = node_pool.as_ptr() as usize;
        let agent_base = fake_agents.as_ptr() as usize;
        let mut cursor = 0usize;
        for (b, &sz) in batch_sizes.iter().enumerate() {
            let sent_addr = node_base + b * 24;
            let first_addr = node_base + perm[cursor] * 24;
            let last_addr = node_base + perm[cursor + sz - 1] * 24;
            node_pool[b] = [last_addr, first_addr, 0];
            for k in 0..sz {
                let idx = perm[cursor + k];
                let prev_addr = if k == 0 { sent_addr } else { node_base + perm[cursor + k - 1] * 24 };
                let next_addr = if k + 1 == sz { sent_addr } else { node_base + perm[cursor + k + 1] * 24 };
                let agent_addr = agent_base + (cursor + k) * 32;
                node_pool[idx] = [prev_addr, next_addr, agent_addr];
            }
            let hdr_addr = batch_hdrs.as_ptr() as usize + b * 64;
            Address::new(hdr_addr).store_plain::<u8>(u8::from(b < 8));
            Address::new(hdr_addr).offset(BATCH_MEMBERS).store_plain::<u64>(sz as u64);
            Address::new(hdr_addr).offset(pathing_batch::proposed::SENTINEL).store_plain::<usize>(sent_addr);
            Address::new(hdr_addr).offset(pathing_batch::RESUME_NODE).store_plain::<usize>(first_addr);
            let mut job = JOB_EMPTY;
            job.batch = hdr_addr;
            job.ordinal = (b + 1) as u32;
            STATE.jobs.set_at(b, job);
            cursor += sz;
        }
        STATE.pass_batches.set(batch_sizes.len() as u32);
        STATE.keyed.set(12);
        STATE.alts.set(0);
        STATE.now.set(12);

        // 1. Run serial `heads_and_rounds_unguarded` and snapshot all 10,000 Tasks.
        let wt = heads_and_rounds_unguarded(1000).expect("serial walk");
        assert_eq!(wt, total as u32);
        let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
        let mut serial_tasks: Vec<Task> = Vec::with_capacity(total);
        for i in 0..total {
            serial_tasks.push(tasks_base.offset(i * size_of::<Task>()).load_plain::<Task>());
        }

        // 2. Zero task buffer, run parallel batch walk across 8 threads, verify 100% bit-for-bit match!
        for i in 0..total {
            tasks_base.offset(i * size_of::<Task>()).store_plain::<Task>(Task {
                agent: 0,
                node: 0,
                list: List { head: 0, size: 0 },
                next: 0,
                batch: 0,
                cheap: 99,
                mapped: 99,
            });
        }
        let mut cursors = [BatchCursor::EMPTY; MAX_BATCHES];
        let (ok, t2, active_len) = heads_with_tick(&mut cursors, 1000);
        assert!(ok && t2 == total as u32 && active_len == batch_sizes.len());
        let cursor_vec: Vec<BatchCursor> = cursors[..active_len].to_vec();
        let next_idx = AtomicUsize::new(0);
        let tasks_raw = tasks_base.value();
        thread::scope(|s| {
            for _ in 0..8 {
                let cv = &cursor_vec;
                let ni = &next_idx;
                s.spawn(move || {
                    loop {
                        let b = ni.fetch_add(1, StdOrd::Relaxed);
                        if b >= cv.len() {
                            break;
                        }
                        assert!(walk_single_batch_keyed(Address::new(tasks_raw), cv[b]));
                    }
                });
            }
        });
        for (i, st) in serial_tasks.iter().enumerate() {
            let pt = tasks_base.offset(i * size_of::<Task>()).load_plain::<Task>();
            assert_eq!(pt.agent, st.agent, "agent mismatch at {i}");
            assert_eq!(pt.node, st.node, "node mismatch at {i}");
            assert_eq!(pt.batch, st.batch, "batch mismatch at {i}");
            assert_eq!(pt.next, st.next, "next mismatch at {i}");
            assert_eq!(pt.cheap, st.cheap, "cheap mismatch at {i}");
            assert_eq!(pt.mapped, st.mapped, "mapped mismatch at {i}");
            assert_eq!(pt.list.head, st.list.head, "list.head mismatch at {i}");
            assert_eq!(pt.list.size, st.list.size, "list.size mismatch at {i}");
        }

        // 3. Measure steady-state 8-thread parallel batch walk vs serial on 10,000 shuffled nodes.
        let freq = os::performance_frequency() as f64;
        let iters = 40usize;
        let t0 = os::performance_counter();
        for _ in 0..iters {
            let mut c = [BatchCursor::EMPTY; MAX_BATCHES];
            let (h_ok, _, alen) = heads_with_tick(&mut c, 1000);
            assert!(h_ok);
            for b in 0..alen {
                assert!(walk_single_batch_keyed(tasks_base, c[b]));
            }
        }
        let t1 = os::performance_counter();
        let single_batch_ns = ((t1 - t0) as f64 * 1e9 / freq) / iters as f64;

        let next_batch = AtomicUsize::new(0);
        let pass_gen = AtomicUsize::new(0);
        let done_workers = AtomicUsize::new(0);
        let stop = AtomicUsize::new(0);
        let par_ns = thread::scope(|s| {
            for _ in 0..7 {
                let cv = &cursor_vec;
                let nb = &next_batch;
                let pg = &pass_gen;
                let dw = &done_workers;
                let st = &stop;
                s.spawn(move || {
                    let mut seen = 0usize;
                    loop {
                        let g = pg.load(StdOrd::Acquire);
                        if g == seen {
                            if st.load(StdOrd::Relaxed) != 0 {
                                break;
                            }
                            core::hint::spin_loop();
                            continue;
                        }
                        seen = g;
                        loop {
                            let b = nb.fetch_add(1, StdOrd::Relaxed);
                            if b >= cv.len() {
                                break;
                            }
                            let _ = walk_single_batch_keyed(Address::new(tasks_raw), cv[b]);
                        }
                        dw.fetch_add(1, StdOrd::Release);
                    }
                });
            }
            let p0 = os::performance_counter();
            for iter in 1..=iters {
                let mut c = [BatchCursor::EMPTY; MAX_BATCHES];
                let (h_ok, _, alen) = heads_with_tick(&mut c, 1000);
                assert!(h_ok && alen == cursor_vec.len());
                next_batch.store(0, StdOrd::Relaxed);
                done_workers.store(0, StdOrd::Relaxed);
                pass_gen.store(iter, StdOrd::Release);
                loop {
                    let b = next_batch.fetch_add(1, StdOrd::Relaxed);
                    if b >= alen {
                        break;
                    }
                    let _ = walk_single_batch_keyed(tasks_base, c[b]);
                }
                while done_workers.load(StdOrd::Acquire) < 7 {
                    core::hint::spin_loop();
                }
            }
            let p1 = os::performance_counter();
            stop.store(1, StdOrd::Relaxed);
            ((p1 - p0) as f64 * 1e9 / freq) / iters as f64
        });

        std::println!(
            "WS_B_BENCH lists_walk_10k: serial_1batch={:.0}ns parallel_8t={:.0}ns ({:.2}x)",
            single_batch_ns,
            par_ns,
            single_batch_ns / par_ns,
        );
    }
}
