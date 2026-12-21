//! Step 3, after the key stage: the agents' events into X4's command queue in the map's order (ascending runtime
//! ID), under the queue's lock; the lock made a read lock (C: ppass_event_order, ppass_splice, ppass_keyed).
use core::mem::offset_of;
use core::sync::atomic::AtomicU32;

use x4::data::event_system;
use x4::sync::X4Lock;
use x4::{Address, Ordering, image};

use super::c_api;
use super::lock_take::downgrade;
use super::state::STATE;
use super::types::{
    EVENTS, Event, LIST_SIZE, List, MANAGER_LOCK, NODE_NEXT, NODE_PREV, OBJECT, OBJECT_ID, TASK_LIST, Task,
};

/// Lock-free fast-list capacity for tasks that emitted waypoint events during `PHASE_KEYS` (usually 0..5).
const EVENT_FAST_CAP: usize = 256;
/// Non-zero when `agent_sync` tracked emitted events into `EVENT_LIST` for this pass.
static EVENT_TRACKED: AtomicU32 = AtomicU32::new(0);
/// Number of tasks that emitted events during `PHASE_KEYS` (> `EVENT_FAST_CAP` falls back to full scan).
static EVENT_COUNT: AtomicU32 = AtomicU32::new(0);
/// Task indices with non-empty event lists written disjointly by key-stage workers.
static EVENT_LIST: [AtomicU32; EVENT_FAST_CAP] = [const { AtomicU32::new(0) }; EVENT_FAST_CAP];

/// Reset per-pass event tracking on the pathing thread before `PHASE_KEYS` starts.
pub fn reset_events() {
    EVENT_COUNT.store(0, Ordering::Relaxed);
    EVENT_TRACKED.store(1, Ordering::Release);
}

/// Record one task `i` that emitted waypoint events during `PHASE_KEYS` (lock-free, overflow-safe).
#[inline]
pub fn record_event(i: u32) {
    let slot = EVENT_COUNT.fetch_add(1, Ordering::Relaxed) as usize;
    if slot < EVENT_FAST_CAP {
        EVENT_LIST[slot].store(i, Ordering::Release);
    }
}

/// C's ppass_event_order: by runtime ID, then by task.
fn event_order(p: &Event, q: &Event) -> i32 {
    if p.key != q.key {
        if p.key < q.key { -1 } else { 1 }
    } else if p.task < q.task {
        -1
    } else {
        i32::from(p.task > q.task)
    }
}

/// The node at `node`'s `field`.
fn link(node: Address, field: usize) -> Address {
    Address::new(node.offset(field).load_plain::<usize>())
}

/// `node`'s `field` set to `to`.
fn set_link(node: Address, field: usize, to: Address) {
    node.offset(field).store_plain::<usize>(to.value());
}

/// Task `task`'s list (all nodes) moved to the end of the command queue `queue`; the list empty again.
fn move_list(list: Address, queue: Address) {
    let size = list.offset(LIST_SIZE).load_plain::<u64>();
    STATE.counts.events_sum.set(STATE.counts.events_sum.get().wrapping_add(size));
    let mine = link(list, offset_of!(List, head));
    let first = link(mine, NODE_NEXT);
    let last = link(mine, NODE_PREV);
    let end = link(queue, offset_of!(List, head));
    let tail = link(end, NODE_PREV);
    set_link(tail, NODE_NEXT, first);
    set_link(first, NODE_PREV, tail);
    set_link(last, NODE_NEXT, end);
    set_link(end, NODE_PREV, last);
    set_link(mine, NODE_NEXT, mine);
    set_link(mine, NODE_PREV, mine);
    let queued = queue.offset(LIST_SIZE);
    queued.store_plain::<u64>(queued.load_plain::<u64>().wrapping_add(size));
    list.offset(LIST_SIZE).store_plain::<u64>(0);
}

/// Append one task's event entry from `tasks_base` if its list is non-empty.
#[inline]
fn push_task_event(tasks_base: Address, i: u32, events: &mut [Event], n: &mut usize) -> bool {
    let task = tasks_base.offset(i as usize * size_of::<Task>());
    if task.offset(TASK_LIST + LIST_SIZE).load_plain::<u64>() == 0 {
        return true;
    }
    if *n == EVENTS {
        c_api::fail(c"pass_events");
        return false;
    }
    let agent = Address::new(task.offset(offset_of!(Task, agent)).load_plain::<usize>());
    let object = agent.offset(OBJECT).load_plain::<usize>();
    let key = if object == 0 { 0 } else { Address::new(object).offset(OBJECT_ID).load_plain::<u64>() };
    events[*n] = Event { key, task: i, pad: 0 };
    *n += 1;
    true
}

/// The tasks with events, keyed by their agents' runtime IDs, into `events`; their count. Uses the lock-free
/// event collector when populated (skipping a 10,000-task scan on the common 0-event pass), falling back to a
/// hoisted full scan on overflow or standalone calls.
fn collect(events: &mut [Event], tasks_base: Address) -> usize {
    let tracked = EVENT_TRACKED.swap(0, Ordering::Acquire) != 0;
    let recorded = EVENT_COUNT.load(Ordering::Acquire) as usize;
    let mut n = 0;
    if tracked && recorded <= EVENT_FAST_CAP {
        for slot in EVENT_LIST.iter().take(recorded) {
            let i = slot.load(Ordering::Acquire);
            if !push_task_event(tasks_base, i, events, &mut n) {
                break;
            }
        }
        return n;
    }
    for i in 0..c_api::task_count() {
        if !push_task_event(tasks_base, i, events, &mut n) {
            break;
        }
    }
    n
}

/// The events of step 2 into the command queue, ascending runtime ID, under X4's lock (C: ppass_splice).
fn splice() {
    let tasks_base = c_api::tasks_table();
    STATE.events.with_mut(|events| {
        let n = collect(events, tasks_base);
        let events = &mut events[..n];
        if n > 1 {
            x4::crt::sort(events, event_order);
        }
        let queue = image::address(event_system::global::COMMAND_QUEUE.rva);
        X4Lock::at(image::address(event_system::global::COMMAND_QUEUE_LOCK.rva)).plain(|| {
            c_api::queue_dirty();
            for event in events.iter() {
                move_list(tasks_base.offset(event.task as usize * size_of::<Task>() + TASK_LIST), queue);
            }
        });
    });
}

/// path_parallel's pass, every key piece done (`fault`: one of them faulted), the write lock held: the events
/// spliced; true: go on with the read lock held.
pub fn keyed(fault: bool) -> bool {
    splice();
    if fault {
        c_api::fail(c"pass_agent");
        return false;
    }
    if STATE.wrong.load(Ordering::SeqCst) != 0 {
        STATE.counts.moved.bump();
        return false;
    }
    downgrade(c_api::manager().offset(MANAGER_LOCK));
    true
}

#[cfg(test)]
mod tests {
    use super::{EVENT_COUNT, EVENT_FAST_CAP, EVENT_LIST, EVENT_TRACKED, record_event, reset_events};
    use x4::Ordering;

    /// Event collector tracks emitted task indices up to `EVENT_FAST_CAP` and signals overflow cleanly.
    #[test]
    fn event_collector_tracks_and_detects_overflow() {
        reset_events();
        assert_eq!(EVENT_TRACKED.load(Ordering::Acquire), 1);
        record_event(19);
        record_event(3);
        assert_eq!(EVENT_COUNT.load(Ordering::Acquire), 2);
        assert_eq!(EVENT_LIST[0].load(Ordering::Acquire), 19);
        assert_eq!(EVENT_LIST[1].load(Ordering::Acquire), 3);
        for i in 0..EVENT_FAST_CAP as u32 {
            record_event(i);
        }
        assert!(EVENT_COUNT.load(Ordering::Acquire) as usize > EVENT_FAST_CAP);
        EVENT_TRACKED.store(0, Ordering::Release);
    }
}
