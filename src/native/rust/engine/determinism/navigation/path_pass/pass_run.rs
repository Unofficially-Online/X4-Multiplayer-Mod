//! The pass in RunPass's place, on the pathing thread: RunPass's five steps in its order, or X4's RunPass where a
//! step does not fit (counted); 'check' runs X4's and compares the map with the pass's tasks (C: ppass_x4,
//! ppass_record, ppass_check, ppass_run).
use core::ffi::c_void;

use x4::data::pathing_manager;
use x4::data::zone::global::{TEMP_PENDING_FLAG, TEMP_PENDING_ZONE};
use x4::guard::{self, Filter};
use x4::{Address, CText, Ordering, image};

use super::c_api;
use super::counts_write::{bank, count_of, count_offset};
use super::events_splice::reset_events;
use super::lock_take::{lock, unlock};
use super::state::STATE;
use super::types::{
    BATCH_BYTES, BATCH_MEMBERS, BATCHES, BATCHES_END, Job, LIST_NEXT, LIST_NODE_AGENT, MANAGER_LOCK, MAP,
    MAX_BATCHES, NEW_AGENTS, NODE_AGENT, NODE_KEY, NODE_LEFT, NODE_PARENT, NODE_RIGHT, OBJECT, OBJECT_ID,
    PASS_TIME, PairFn, PassFn, VECTOR_STRIDE, run_pass_at,
};
use crate::perf::pipe_far::third;
use crate::perf::pipe_path::early;
use crate::perf::v3_register;

/// The word at `at`, as an address.
fn word(at: Address) -> Address {
    Address::new(at.load_plain::<usize>())
}

/// X4's RunPass (or the test's).
fn x4_pass(manager: Address) {
    v3_register::forget();
    let run = STATE.tests.run_pass.get().or_else(|| run_pass_at().as_c_fn::<PassFn>());
    if let Some(run) = run {
        run(manager.as_c().cast::<c_void>());
    }
}

/// The batches of both vectors.
fn batches(manager: Address) -> u32 {
    let of = |v: usize| {
        let begin = word(manager.offset(BATCHES + v * VECTOR_STRIDE)).value();
        let end = word(manager.offset(BATCHES_END + v * VECTOR_STRIDE)).value();
        end.saturating_sub(begin) / BATCH_BYTES
    };
    (of(0) + of(1)) as u32
}

/// path_parallel's batches in RunPass's order: those of the first vector, then those of the second (kind 3), less
/// those the step leaves out (X4MP_PIPE_FAR_THIRD); the ships of all of them, None when no batch is in the pass or
/// more than its table holds.
fn record(manager: Address) -> Option<u64> {
    third::begin(early::tick(), batches(manager));
    let mut n: u32 = 0;
    let mut place: u32 = 0;
    let mut ships: u64 = 0;
    for v in 0..2usize {
        let mut batch = word(manager.offset(BATCHES + v * VECTOR_STRIDE));
        let end = word(manager.offset(BATCHES_END + v * VECTOR_STRIDE)).value();
        while batch.value() < end {
            if n as usize >= MAX_BATCHES {
                return None;
            }
            let members = batch.offset(BATCH_MEMBERS).load_plain::<u64>();
            ships = ships.wrapping_add(members);
            let b = place as usize;
            place += 1;
            if third::leaves(b, v == 1, batch, members) {
                batch = batch.offset(BATCH_BYTES);
                continue;
            }
            third::takes(n as usize, b, v == 1, batch);
            let job = Job {
                batch: batch.value(),
                start: 0,
                cursor_after: 0,
                members,
                hash: 0,
                chain: 0,
                first: 0,
                count: 0,
                unmapped_first: 0,
                ordinal: place,
                third: v as u8,
                pad: [0; 7],
            };
            c_api::job_at(n).store_plain::<Job>(job);
            n += 1;
            batch = batch.offset(BATCH_BYTES);
        }
    }
    c_api::set_pass_batches(n);
    (c_api::pass_batches() != 0).then_some(ships)
}

/// The map's node after `node` in order: right, then left all the way; else up to the first parent reached from its
/// left.
fn next_node(node: Address, header: Address) -> Address {
    let mut next = word(node.offset(NODE_RIGHT));
    if !next.is_null() {
        let mut left = word(next.offset(NODE_LEFT));
        while !left.is_null() {
            next = left;
            left = word(next.offset(NODE_LEFT));
        }
        return next;
    }
    let mut from = node;
    next = word(node.offset(NODE_PARENT));
    while next != header && word(next.offset(NODE_LEFT)) != from {
        from = next;
        next = word(next.offset(NODE_PARENT));
    }
    next
}

/// One agent of the map compared with the pass: its task, its runtime ID, its count in the bank `bank`.
fn check_agent(node: Address, bank: u32) {
    let counts = &STATE.counts;
    counts.checks.bump();
    let agent = word(node.offset(NODE_AGENT));
    if agent.is_null() || !c_api::map_has(agent) {
        counts.check_set.bump();
        return;
    }
    let object = word(agent.offset(OBJECT));
    let runtime = if object.is_null() { 0 } else { object.offset(OBJECT_ID).load_plain::<u64>() };
    if runtime != node.offset(NODE_KEY).load_plain::<u64>() {
        counts.check_key.bump();
    }
    if agent.offset(count_offset(bank)).load_plain::<u64>() != count_of(agent) {
        counts.check_tail.bump();
    }
}

/// 'check', after X4's RunPass: the map of all agents against the pass's tasks (a fault counts as a set
/// difference).
fn check(manager: Address) {
    let header = manager.offset(MAP);
    let bank = bank();
    let walked = guard::catch(Filter::Any, || {
        let mut node = word(header.offset(NODE_KEY));
        while node != header {
            check_agent(node, bank);
            node = next_node(node, header);
        }
        if header.offset(NODE_AGENT).load_plain::<u64>() != u64::from(c_api::task_count()) {
            STATE.counts.check_set.bump();
        }
    });
    if walked.is_err() {
        STATE.counts.check_set.bump();
    }
}

/// The 'check' failures so far.
pub fn check_failures() -> u64 {
    let counts = &STATE.counts;
    counts.check_set.get().wrapping_add(counts.check_key.get()).wrapping_add(counts.check_tail.get())
}

/// The pass runs here: in a session's admitted frames with path_parallel's tables.
fn inside() -> bool {
    c_api::ppar_on()
        && c_api::stats_active() != 0
        && (c_api::boot_mode() == 0 || c_api::boot_phase() == 3)
        && c_api::ppar_tables()
}

/// 'check' runs X4's pass this step: before the step it turns own, or after any difference.
fn checking() -> bool {
    STATE.mode.get() == 2 && {
        let from = STATE.from.get();
        from == 0 || c_api::stats_issued() < from || check_failures() != 0
    }
}

/// A new temporary zone waits: RunPass clears the slot when its zone is in its sector.
fn zone_waits() -> bool {
    image::load_value::<i32>(&TEMP_PENDING_FLAG) != 0 && image::load_value::<i64>(&TEMP_PENDING_ZONE) != 0
}

/// Step 1, the write lock held: the new agents dealt into batches by X4's own calls (or the test's), the list
/// cleared.
fn assign_new(manager: Address) {
    let list = manager.offset(NEW_AGENTS);
    let sentinel = word(list.offset(LIST_NEXT));
    if word(sentinel.offset(LIST_NEXT)) == sentinel {
        return;
    }
    let assign =
        STATE.tests.assign.get().unwrap_or_else(|| {
            pathing_manager::proposed::function::ASSIGN_AGENT_TO_BATCH.as_c_fn::<PairFn>()
        });
    let mut node = word(sentinel.offset(LIST_NEXT));
    while node != sentinel {
        let agent = word(node.offset(LIST_NODE_AGENT));
        assign(manager.as_c().cast::<c_void>(), agent.as_c().cast::<c_void>());
        v3_register::assigned(agent);
        node = word(node.offset(LIST_NEXT));
        STATE.counts.new.bump();
    }
    let clear = STATE
        .tests
        .clear
        .get()
        .unwrap_or_else(|| pathing_manager::function::CLEAR_LIST.as_c_fn::<extern "C" fn(*mut c_void)>());
    clear(list.as_c().cast::<c_void>());
}

/// Steps 2 to 5 through path_parallel's pass, the write lock held; true: the pass ran (the write lock still held),
/// false: nothing updated (counted).
fn own_pass(manager: Address) -> bool {
    STATE.time.set(manager.offset(PASS_TIME).load_plain::<f64>());
    STATE.wrong.swap(0, Ordering::SeqCst);
    let counts = &STATE.counts;
    let Some(members) = record(manager) else {
        counts.walk.bump();
        return false;
    };
    if members != manager.offset(MAP + NODE_AGENT).load_plain::<u64>() {
        counts.sizes.bump();
        return false;
    }
    let moved = counts.moved.get();
    reset_events();
    c_api::set_manager(manager);
    let run = c_api::ppar_pass(manager);
    c_api::set_manager(Address::new(0));
    if !run && counts.moved.get() == moved {
        counts.walk.bump();
    }
    run
}

/// Run's call of RunPass, through the page's jump: the pass here, or X4's (C: ppass_run).
pub fn run(manager: Address) {
    let forward = early::begins(manager);
    third::end();
    v3_register::pass_starts();
    if !forward {
        return; // the early pass was ahead of a clock that slowed: no time to go through
    }
    let counts = &STATE.counts;
    if !inside() {
        counts.outside.bump();
        x4_pass(manager);
        return;
    }
    if checking() {
        x4_pass(manager);
        check(manager);
        return;
    }
    if zone_waits() {
        counts.slot.bump();
        x4_pass(manager);
        return;
    }
    let lock_at = manager.offset(MANAGER_LOCK);
    lock(lock_at);
    assign_new(manager);
    if !own_pass(manager) {
        unlock(lock_at);
        x4_pass(manager);
        return;
    }
    unlock(lock_at); // path_parallel's pass came back from step 5 with the write lock
    counts.own.bump();
    counts.sum_head_us.set(counts.sum_head_us.get().wrapping_add(c_api::last_walk_us()));
    STATE.stage.set(CText::of(c"done"));
}
