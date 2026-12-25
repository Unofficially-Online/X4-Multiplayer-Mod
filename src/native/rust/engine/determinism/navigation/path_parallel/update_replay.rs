//! UpdateBatch's bookkeeping, replayed on the pathing thread around the groups (C: ppar_splice_all,
//! ppar_walk_check, ppar_readers_enter, ppar_readers_leave, ppar_barrier, ppar_run_inline): every task's command
//! list into X4's queue in the inline order, the batches walked again to see none changed, the view cache's
//! reader registration, the barrier's count down; and the fallback that runs a pass as the inline mode does.
use core::ffi::c_void;
use core::mem::offset_of;
use core::sync::atomic::AtomicU32;

use x4::c::slice_mut;
use x4::data::{
    component, component_view_cache, event_system, pathing_batch, pathing_list_node, pathing_manager,
    thread_state,
};
use x4::guard::{self, Filter};
use x4::mem::prefetch;
use x4::sync::X4Lock;
use x4::thread::Handle;
use x4::{Address, Cell, Ordering, gate, image, lockstep};

use super::c_api;
use super::groups_run::{ThreadContext, spin};
use super::keyed_turns::rank_order;
use super::lists_walk::{BATCH_MEMBERS, NODE_NEXT};
use super::state::STATE;
use super::tables_make::{TOKEN_AUX, fail_at, job, tls_here, token_index};
use super::types::{List, MAX_BATCHES, Node, Rank, TRAVEL_DOMAIN, Task, UpdateFn};

/// How far ahead the walk check asks for a task's node (6 Dec: the chain's misses, up to 1 ms of 19,800
/// agents).
const CHECK_AHEAD: u32 = 16;
/// Lock-free spliced-task fast-list capacity (typical passes splice 2..25 of ~10,000 tasks).
const SPLICED_CAP: usize = 512;

/// Non-zero when `groups_run` recorded non-empty command lists into `SPLICED_LIST` for the current pass.
static SPLICED_TRACKED: AtomicU32 = AtomicU32::new(0);
/// Number of non-empty task lists appended during `PHASE_GROUPS` (> `SPLICED_CAP` triggers full scan).
static SPLICED_COUNT: AtomicU32 = AtomicU32::new(0);
/// Task indices whose `Task.list.size != 0` after `agent_update` (written disjointly by workers).
static SPLICED_LIST: [AtomicU32; SPLICED_CAP] = [const { AtomicU32::new(0) }; SPLICED_CAP];
/// Active token address for helper-overlapped parallel `walk_check` (0 when synchronous).
static ACTIVE_CHECK_TOKEN: Cell<usize> = Cell::new(0);

/// Reset per-pass spliced-task collection before `PHASE_GROUPS` starts.
pub fn reset_spliced() {
    SPLICED_COUNT.store(0, Ordering::Relaxed);
    SPLICED_TRACKED.store(1, Ordering::Release);
}

/// Record one task `i` that emitted commands during `PHASE_GROUPS` (lock-free, overflow-safe).
#[inline]
pub fn record_spliced(i: u32) {
    let slot = SPLICED_COUNT.fetch_add(1, Ordering::Relaxed) as usize;
    if slot < SPLICED_CAP {
        SPLICED_LIST[slot].store(i, Ordering::Release);
    }
}

/// Comparator ordering ranks by ascending task index (inline/unkeyed splice order).
fn task_order(x: &Rank, y: &Rank) -> i32 {
    if x.task < y.task { -1 } else { i32::from(x.task > y.task) }
}

/// The pointer at `at`.
#[inline]
fn pointer(at: Address) -> Address {
    Address::new(at.load_plain::<usize>())
}

/// The list at `list` (all its nodes) moved to the end of the command queue `queue`; the list empty again.
pub(super) fn move_list(list: Address, queue: Address) {
    let size = list.offset(offset_of!(List, size)).load_plain::<u64>();
    let mine = pointer(list.offset(offset_of!(List, head)));
    let first = pointer(mine.offset(offset_of!(Node, next)));
    let last = pointer(mine.offset(offset_of!(Node, prev)));
    let end = pointer(queue.offset(offset_of!(List, head)));
    let tail = pointer(end.offset(offset_of!(Node, prev)));
    tail.offset(offset_of!(Node, next)).store_plain::<usize>(first.value());
    first.offset(offset_of!(Node, prev)).store_plain::<usize>(tail.value());
    last.offset(offset_of!(Node, next)).store_plain::<usize>(end.value());
    end.offset(offset_of!(Node, prev)).store_plain::<usize>(last.value());
    mine.offset(offset_of!(Node, next)).store_plain::<usize>(mine.value());
    mine.offset(offset_of!(Node, prev)).store_plain::<usize>(mine.value());
    let queued = queue.offset(offset_of!(List, size));
    queued.store_plain::<u64>(queued.load_plain::<u64>().wrapping_add(size));
    list.offset(offset_of!(List, size)).store_plain::<u64>(0);
}

/// X4's command queue and its lock; `body` runs with the lock held and the queue marked dirty.
pub(super) fn with_queue(body: impl FnOnce(Address)) {
    let queue = image::address(event_system::global::COMMAND_QUEUE.rva);
    X4Lock::at(image::address(event_system::global::COMMAND_QUEUE_LOCK.rva)).plain(|| {
        c_api::queue_dirty();
        body(queue);
    });
}

/// Rank `n` of the splice (C's `&ppar_ranks[n]`).
#[inline]
fn rank_at(n: u32) -> Address {
    Address::new(STATE.tables.ranks.get() as usize).offset(n as usize * size_of::<Rank>())
}

/// Every task's list into the command queue, in the inline order (keyed: by key), under X4's lock (the batch
/// job's splice). Uses the lock-free spliced-task list when populated, falling back to full scan on overflow.
pub fn splice_all() {
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    let list_size_off = offset_of!(Task, list) + offset_of!(List, size);
    let tracked = SPLICED_TRACKED.swap(0, Ordering::Acquire) != 0;
    let recorded = SPLICED_COUNT.load(Ordering::Acquire) as usize;
    let use_fast = tracked && recorded <= SPLICED_CAP;
    let mut n = 0u32;
    if use_fast {
        for slot in SPLICED_LIST.iter().take(recorded) {
            let i = slot.load(Ordering::Acquire);
            if tasks_base.offset(i as usize * size_of::<Task>() + list_size_off).load_plain::<u64>() != 0 {
                let r = rank_at(n);
                r.offset(offset_of!(Rank, id))
                    .store_plain::<u64>(ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>());
                r.offset(offset_of!(Rank, task)).store_plain::<u32>(i);
                n += 1;
            }
        }
    } else {
        for i in 0..STATE.ntasks.get() {
            if tasks_base.offset(i as usize * size_of::<Task>() + list_size_off).load_plain::<u64>() != 0 {
                let r = rank_at(n);
                r.offset(offset_of!(Rank, id))
                    .store_plain::<u64>(ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>());
                r.offset(offset_of!(Rank, task)).store_plain::<u32>(i);
                n += 1;
            }
        }
    }
    if n > 1 {
        if STATE.now.get() != 0 {
            x4::crt::sort(slice_mut(STATE.tables.ranks.get(), n as usize), rank_order);
        } else if use_fast {
            // Fast list collected in worker completion order: restore exact ascending task order.
            x4::crt::sort(slice_mut(STATE.tables.ranks.get(), n as usize), task_order);
        }
    }
    STATE.timings.spliced.set(n);
    super::late_commands::splice(|queue| {
        for r in 0..n {
            let t = rank_at(r).offset(offset_of!(Rank, task)).load_plain::<u32>();
            move_list(tasks_base.offset(t as usize * size_of::<Task>() + offset_of!(Task, list)), queue);
        }
    });
}

/// Verify batch `b`'s linked list still matches its recorded task nodes and agents (read-only, fault-guarded).
fn walk_check_batch(tasks_base: Address, b: usize) -> bool {
    guard::catch(Filter::Any, || {
        let j = job(b);
        let batch = Address::new(j.batch);
        let sentinel = pointer(batch.offset(pathing_batch::proposed::SENTINEL));
        let mut node = Address::new(j.start);
        if batch.offset(BATCH_MEMBERS).load_plain::<u64>() != j.members {
            return false;
        }
        for i in 0..j.count {
            if node.value() == sentinel.value() {
                node = pointer(sentinel.offset(NODE_NEXT));
            }
            let k_addr = tasks_base.offset((j.first + i) as usize * size_of::<Task>());
            let k_agent = k_addr.load_plain::<usize>();
            let k_node = k_addr.offset(offset_of!(Task, node)).load_plain::<usize>();
            if i + CHECK_AHEAD < j.count {
                prefetch(pointer(
                    tasks_base
                        .offset((j.first + i + CHECK_AHEAD) as usize * size_of::<Task>())
                        .offset(offset_of!(Task, node)),
                ));
            }
            if node.value() != k_node
                || pointer(node.offset(pathing_list_node::proposed::AGENT)).value() != k_agent
            {
                return false;
            }
            node = pointer(node.offset(NODE_NEXT));
        }
        true
    })
    .unwrap_or(false)
}

/// Publish helper-overlapped parallel `walk_check` for `own_pass` immediately after `PHASE_GROUPS` joins.
pub fn begin_parallel_walk_check(t: Address, batches: u32) {
    let Some(idx) = token_index(t) else {
        ACTIVE_CHECK_TOKEN.set(0);
        return;
    };
    let n = (batches as usize).min(MAX_BATCHES) as u32;
    let aux = &TOKEN_AUX[idx];
    aux.check_next.store(0, Ordering::Relaxed);
    aux.check_done.store(0, Ordering::Relaxed);
    aux.check_ok.store(1, Ordering::Relaxed);
    aux.check_total.store(n, Ordering::Relaxed);
    aux.check_ready.store(1, Ordering::Release);
    ACTIVE_CHECK_TOKEN.set(t.value());
}

/// Claim and verify any remaining `walk_check` batches for token `t` (safe for helpers and pathing thread).
pub fn help_walk_check(t: Address) -> bool {
    let Some(idx) = token_index(t) else {
        return false;
    };
    let aux = &TOKEN_AUX[idx];
    if aux.check_ready.load(Ordering::Acquire) == 0 {
        return false;
    }
    let total = aux.check_total.load(Ordering::Relaxed);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let mut did = false;
    loop {
        let b = aux.check_next.fetch_add(1, Ordering::Relaxed);
        if b >= total {
            break;
        }
        if !walk_check_batch(tasks_base, b as usize) {
            aux.check_ok.store(0, Ordering::Relaxed);
        }
        aux.check_done.fetch_add(1, Ordering::Release);
        did = true;
    }
    did
}

/// Every batch's members walked again as UpdateBatch walked them: true when no batch changed during the pass
/// (a fault: changed). Joins helper-overlapped parallel verification when armed, else verifies synchronously.
pub fn walk_check() -> bool {
    let token_val = ACTIVE_CHECK_TOKEN.get();
    if token_val != 0 {
        ACTIVE_CHECK_TOKEN.set(0);
        let t = Address::new(token_val);
        if let Some(idx) = token_index(t) {
            let aux = &TOKEN_AUX[idx];
            let _ = help_walk_check(t);
            let total = aux.check_total.load(Ordering::Relaxed);
            let mut spins = 0u32;
            while aux.check_done.load(Ordering::Acquire) < total {
                spin(&mut spins);
            }
            let ok = aux.check_ok.load(Ordering::Acquire) != 0;
            aux.check_ready.store(0, Ordering::Release);
            return ok;
        }
    }
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    for b in 0..STATE.pass_batches.get() as usize {
        if !walk_check_batch(tasks_base, b) {
            return false;
        }
    }
    true
}

/// The check of a quick pass (X4MP_V3_REGISTER): every batch still has the ships it had when the pass began.
pub fn counts_check() -> bool {
    (0..STATE.pass_batches.get() as usize).all(|b| {
        let j = job(b);
        Address::new(j.batch).offset(BATCH_MEMBERS).load_plain::<u64>() == j.members
    })
}

/// UpdateBatch's view cache reader registration (0xeaecec..0xeaed35): a reader more while there are readers,
/// else under the cache's lock.
pub fn readers_enter() {
    let readers = image::address(component_view_cache::global::READERS.rva);
    let mut n = readers.load_plain::<i32>();
    while n != 0 {
        if readers.compare_exchange_i32(n, n.wrapping_add(1)) == n {
            return;
        }
        n = readers.load_plain::<i32>();
    }
    X4Lock::at(image::address(component_view_cache::global::LOCK.rva)).plain(|| {
        readers.increment_i32();
    });
}

/// UpdateBatch's reader release (0xeaeea5..0xeaeebe): the last reader sets the cache's event.
pub fn readers_leave() {
    if image::address(component_view_cache::global::READERS.rva).decrement_i32() == 0 {
        let event = image::address(component::global::VIEW_CACHE_NO_READERS_EVENT.rva);
        if let Some(event) = Handle::from_raw(event.load_plain::<*mut c_void>()) {
            event.set();
        }
    }
}

/// UpdateBatch's tail once per recorded batch (0xeaee60..0xeaee9e): the manager's pending jobs counted down
/// under its lock, the barrier released at 0.
pub fn barrier(manager: Address, batches: u32) {
    X4Lock::at(manager.offset(pathing_manager::JOBS_LOCK)).plain(|| {
        let jobs = manager.offset(pathing_manager::JOBS_PENDING);
        for _ in 0..batches {
            let pending = jobs.load_plain::<i32>();
            if pending != 0 {
                jobs.store_plain::<i32>(pending.wrapping_sub(1));
                if pending == 1
                    && let Some(barrier) =
                        Handle::from_raw(manager.offset(pathing_manager::BARRIER).load_plain::<*mut c_void>())
                {
                    barrier.release(1);
                }
            }
        }
    });
}

/// X4's UpdateBatch, or a test's.
fn update_batch() -> Option<UpdateFn> {
    STATE.tests.update.get().or_else(|| Some(pathing_manager::function::UPDATE_BATCH.as_c_fn::<UpdateFn>()))
}

/// A pass the walk could not lay out, run as the inline mode runs it: batch after batch with X4's UpdateBatch
/// (its tail counts the barrier down), each list spliced after its batch; counted (inline=), no stop.
pub fn run_inline(manager: Address, n: u32) {
    let tls = tls_here();
    if tls.is_null() || STATE.tables.task_heads.get().is_null() {
        fail_at(c"inline");
        barrier(manager, n);
        return;
    }
    STATE.timings.inline_passes.bump();
    if STATE.keyed.get() != 0 {
        fail_at(c"keyed_inline");
    }
    let Some(update) = update_batch() else {
        return;
    };
    for b in 0..n as usize {
        let j = job(b);
        let head = Address::new(STATE.tables.task_heads.get() as usize).offset(b * size_of::<Node>());
        head.offset(offset_of!(Node, next)).store_plain::<usize>(head.value());
        head.offset(offset_of!(Node, prev)).store_plain::<usize>(head.value());
        let mut list = List { head: head.value(), size: 0 };
        let key = lockstep::seed(TRAVEL_DOMAIN, gate::tick(), u64::from(j.ordinal), 0, 0, 0);
        let batch = Address::new(j.batch);
        let saved = ThreadContext::save(tls);
        guard::finally(
            || {
                ThreadContext::clear(tls);
                tls.offset(thread_state::RNG_STATE).store_plain::<u64>(key);
                let kind = batch.load_plain::<u8>();
                update(manager.as_c().cast(), (&raw mut list).cast(), batch.offset(8).as_c().cast(), kind);
            },
            || saved.restore(tls),
        );
        with_queue(|queue| {
            if list.size != 0 {
                move_list(Address::new((&raw mut list) as usize), queue);
            }
        });
    }
    STATE.timings.last_tick.set(gate::tick());
    STATE.timings.passes.bump();
    STATE.timings.batches.set(STATE.timings.batches.get().wrapping_add(u64::from(n)));
}

#[cfg(test)]
mod tests {
    use super::{SPLICED_CAP, SPLICED_COUNT, SPLICED_LIST, SPLICED_TRACKED, record_spliced, reset_spliced};
    use x4::Ordering;

    /// Spliced-task collector records tasks up to `SPLICED_CAP` and signals overflow cleanly above it.
    #[test]
    fn spliced_collector_tracks_and_detects_overflow() {
        reset_spliced();
        assert_eq!(SPLICED_TRACKED.load(Ordering::Acquire), 1);
        record_spliced(42);
        record_spliced(7);
        assert_eq!(SPLICED_COUNT.load(Ordering::Acquire), 2);
        assert_eq!(SPLICED_LIST[0].load(Ordering::Acquire), 42);
        assert_eq!(SPLICED_LIST[1].load(Ordering::Acquire), 7);
        for i in 0..SPLICED_CAP as u32 {
            record_spliced(i);
        }
        assert!(SPLICED_COUNT.load(Ordering::Acquire) as usize > SPLICED_CAP);
        SPLICED_TRACKED.store(0, Ordering::Release);
    }
}
