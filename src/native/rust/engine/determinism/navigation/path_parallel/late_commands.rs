//! The pathing pass's commands kept until its join (X4MP_PIPE_PATH, perf/pipe_path; from own path 4 of 18 Dec).
//! X4's queue lock protects the links, but a flush of the running step could still see one client's commands a
//! step earlier than the other's. The same ranked task lists are put together on the pass's thread and published
//! once, on the frame thread, after the pass's token. No payload, agent or bank is copied, and a new pass cannot
//! reuse a list that still waits.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Address, Cell, Row, os};

use super::state::STATE;
use super::tables_make::fail_at;
use super::types::{List, Node, STOP_REASON};
use super::update_replay::{move_list, with_queue};
use crate::perf::pipe_path;
use crate::perf::pipe_path::early;

/// Only the recorded pass may acquire an empty list.
const EMPTY: u32 = 0;
/// One writer owns the sentinel until it publishes its result.
const WRITING: u32 = 1;
/// A complete list, including an explicitly empty result.
const READY: u32 = 2;
/// The owner of the completion token is publishing the list.
const DRAINING: u32 = 3;

/// All links remain private until the frame thread appends them under the engine lock.
/// The production instance is static. Neither the sentinel nor the list moves in use.
struct Pending {
    /// Ownership of the non-atomic fields below.
    state: AtomicU32,
    /// Admitted frame that produced these nodes.
    tick: Cell<u64>,
    /// The same list representation as each task.
    list: Cell<List>,
    /// Its private sentinel, never transferred to the engine.
    head: Cell<Node>,
}

impl Pending {
    /// No links are live until the first writer initializes the sentinel in place.
    const fn new() -> Self {
        Self {
            state: AtomicU32::new(EMPTY),
            tick: Cell::new(0),
            list: Cell::new(List { head: 0, size: 0 }),
            head: Cell::new(Node { next: 0, prev: 0, value: [0; 0x30] }),
        }
    }

    /// The queue is a circular list even when the group updates produced no commands.
    fn stage(&self, tick: u64, collect: impl FnOnce(Address)) -> bool {
        if self.state.compare_exchange(EMPTY, WRITING, AcqRel, Acquire).is_err() {
            return false;
        }
        let head = self.head.as_ptr() as usize;
        self.head.set(Node { next: head, prev: head, value: [0; 0x30] });
        self.list.set(List { head, size: 0 });
        self.tick.set(tick);
        collect(Address::new(self.list.as_ptr() as usize));
        self.state.store(READY, Release);
        true
    }

    /// Never publish a different frame's nodes or allow a second consumer, including on stop.
    fn drain(&self, tick: u64, publish: impl FnOnce(Address, u64)) -> Option<u64> {
        self.state.compare_exchange(READY, DRAINING, AcqRel, Acquire).ok()?;
        if self.tick.get() != tick {
            self.state.store(READY, Release);
            return None;
        }
        let count = self.list.get().size;
        publish(Address::new(self.list.as_ptr() as usize), count);
        let sentinel = self.head.as_ptr() as usize;
        let head = self.head.get();
        if self.list.get().size != 0 || head.next != sentinel || head.prev != sentinel {
            return None;
        }
        self.state.store(EMPTY, Release);
        Some(count)
    }
}

/// The pathing thread keeps exactly one list per admitted pass.
static PENDING: Pending = Pending::new();
/// The hand-over is armed for this session.
static ENABLED: AtomicBool = AtomicBool::new(false);
/// Complete passes, empty passes included.
static STAGED: AtomicU64 = AtomicU64::new(0);
/// Joins of a pass that was over before the step went on and had kept nothing (X4's inline fallback).
static NONE: AtomicU64 = AtomicU64::new(0);
/// Successful frame-thread publications.
static DRAINED: AtomicU64 = AtomicU64::new(0);
/// Original nonempty task lists.
static LISTS: AtomicU64 = AtomicU64::new(0);
/// Actual command nodes transferred to the live queue.
static NODES: AtomicU64 = AtomicU64::new(0);
/// Inclusive frame-thread publication time.
static DRAIN_NS: AtomicU64 = AtomicU64::new(0);
/// Refused transfers invalidate the trial.
static FAILED: AtomicU64 = AtomicU64::new(0);

/// Before any pass (path_parallel's install). A list still waiting is never forgotten; a failed private-list
/// check leaves the hand-over off (X4's queue as before), which refuses the switch.
pub(crate) fn arm(asked: bool) -> bool {
    let enabled = asked && check() && PENDING.state.load(Acquire) == EMPTY;
    for counter in [&STAGED, &NONE, &DRAINED, &LISTS, &NODES, &DRAIN_NS, &FAILED] {
        counter.store(0, Relaxed);
    }
    ENABLED.store(enabled, Release);
    enabled
}

/// At the stop, after the last join: X4's queue as before.
pub(crate) fn restore() {
    ENABLED.store(false, Release);
}

/// The hand-over is armed for this session (posts_keep installs its jump only then).
pub(super) fn armed() -> bool {
    ENABLED.load(Acquire)
}

/// An empty sentinel alone cannot prove that the last publication completed.
fn idle(pending: &Pending, staged: u64, drained: u64) -> bool {
    pending.state.load(Acquire) == EMPTY && staged == drained
}

/// This pass's commands and posts are kept: armed, and the gate released this pass to join it itself.
pub(super) fn selected() -> bool {
    ENABLED.load(Acquire) && pipe_path::keeping()
}

/// A missing or unconsumed pass stops the session before another release.
fn refuse() -> u32 {
    FAILED.fetch_add(1, Relaxed);
    fail_at(c"late_commands");
    STOP_REASON
}

/// The pass's lists (its own thread, after its groups): kept for the join, or into X4's queue under its lock.
pub(super) fn splice(collect: impl FnOnce(Address)) {
    if !selected() {
        with_queue(collect);
    } else if PENDING.stage(early::tick(), collect) {
        LISTS.fetch_add(u64::from(STATE.timings.spliced.get()), Relaxed);
        STAGED.fetch_add(1, Relaxed);
    } else {
        refuse();
    }
}

/// The frame thread, after the pass's token was taken and given back: the kept commands into X4's queue.
/// `over`: the pass ended before the step went on, so commands it put into X4's queue itself (the inline
/// fallback) are where they always were. Else a pass that kept nothing is refused: the stop's reason.
pub(crate) fn joined(over: bool) -> Option<u32> {
    if !ENABLED.load(Acquire) {
        return None;
    }
    if over && PENDING.state.load(Acquire) == EMPTY {
        NONE.fetch_add(1, Relaxed);
        return None;
    }
    let start = os::now_ns();
    let Some(nodes) = PENDING.drain(early::tick(), |list, count| {
        with_queue(|queue| {
            if count != 0 {
                move_list(list, queue);
            }
        });
    }) else {
        return Some(refuse());
    };
    DRAIN_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    DRAINED.fetch_add(1, Relaxed);
    NODES.fetch_add(nodes, Relaxed);
    None
}

/// The late_cmd_* fields: stage + none = joins, drain = stage, bad 0.
pub(crate) fn status(row: &mut Row<'_>) {
    if ENABLED.load(Acquire) {
        row.u64("late_cmd_stage", STAGED.load(Relaxed));
        row.u64("late_cmd_none", NONE.load(Relaxed));
        row.u64("late_cmd_drain", DRAINED.load(Relaxed));
        row.u64("late_cmd_lists", LISTS.load(Relaxed));
        row.u64("late_cmd_nodes", NODES.load(Relaxed));
        row.u64("late_cmd_ns", DRAIN_NS.load(Relaxed));
        row.u64("late_cmd_bad", FAILED.load(Relaxed));
        row.uint("late_cmd_state", PENDING.state.load(Acquire));
    }
}

/// Private circular lists only. Prove concatenation, late visibility, ownership and reuse.
pub(super) fn check() -> bool {
    let pass = Pending::new();
    let output = Pending::new();
    let mut nodes = [Node { next: 0, prev: 0, value: [0; 0x30] }; 3];
    let addresses = nodes.each_mut().map(|node| node as *mut Node as usize);
    let append = |queue: Address, index: usize| {
        let mut head = Node { next: addresses[index], prev: addresses[index], value: [0; 0x30] };
        let sentinel = (&raw mut head) as usize;
        let mut list = List { head: sentinel, size: 1 };
        Address::new(addresses[index]).store_plain(Node {
            next: sentinel,
            prev: sentinel,
            value: [index as u8; 0x30],
        });
        move_list(Address::new((&raw mut list) as usize), queue);
    };
    if !idle(&pass, 0, 0)
        || idle(&pass, 1, 0)
        || !output.stage(1, |q| append(q, 0))
        || !pass.stage(3, |q| {
            append(q, 2);
            append(q, 1);
        })
        || idle(&pass, 1, 1)
        || pass.stage(4, |_| {})
        || pass.drain(2, |_, _| {}).is_some()
        || output.list.get().size != 1
        || output.head.get().prev != addresses[0]
    {
        return false;
    }
    let queue = Address::new(output.list.as_ptr() as usize);
    let tail = output.head.as_ptr() as usize;
    pass.drain(3, |list, _| move_list(list, queue)) == Some(2)
        && pass.drain(3, |_, _| {}).is_none()
        && output.list.get().size == 3
        && output.head.get().next == addresses[0]
        && output.head.get().prev == addresses[1]
        && nodes[0].prev == tail
        && nodes[0].next == addresses[2]
        && nodes[2].prev == addresses[0]
        && nodes[2].next == addresses[1]
        && nodes[1].prev == addresses[2]
        && nodes[1].next == tail
        && pass.stage(4, |_| {})
        && pass.drain(4, |_, _| {}) == Some(0)
        && idle(&pass, 2, 2)
}

#[cfg(test)]
mod tests {
    /// The private-list check (arm runs it too): concatenation,
    /// late visibility, one owner per list and reuse after a drain.
    #[test]
    fn private_lists_hand_over_once() {
        assert!(super::check());
    }
}
