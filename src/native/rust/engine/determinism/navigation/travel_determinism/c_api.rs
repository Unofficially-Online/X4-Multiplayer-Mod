//! What the C unit sees of Travel determinism while C code still reads it (tools/dev/rust_shell.py): the queue
//! wrapper the thunk calls, the timings path_release stamps, the rows, the state the kept C arming, path_parallel and
//! the tests use, and the calls into the identities, path_determinism's hash, the seeds and path_parallel.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{LargeInteger, Volatile};
use crate::win_ffi::c_long;
use x4::{Address, Row};

use super::batches_apply::{apply_queue, read_tls_block};
use super::lua_export;
use super::rows_write::{write_join_row, write_status};
use super::state::STATE;
use super::timings_count::{count_join, count_post, count_pre};
use super::types::{CAPACITY, DOMAIN, POST_PARTS, PRE_PARTS};

/// X4's job queue call (C's travel_queue_fn): manager, callback, payload, category, priority.
pub type QueueFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_uint, c_uint) -> c_int;
/// A batch job (C's travel_job_fn): payload, scratch.
pub type JobFn = extern "C" fn(*mut c_void, *mut c_void);

/// X4's code a queue call is checked against: its job thunk and RunPass's batch job.
#[derive(Clone, Copy)]
pub struct X4Calls {
    /// The job thunk RunPass queues its batches with.
    pub job_thunk: Address,
    /// The batch job a payload must name.
    pub body: Address,
}

/// The saved ID of a runtime ID (world_identity.h), 0 for none.
pub fn saved_id(runtime: u64) -> u64 {
    saved_id_c(runtime)
}

/// path_determinism's FNV-1a over one 8-byte word.
pub fn fnv_word(hash: u64, word: u64) -> u64 {
    fnv_word_c(hash, word)
}

/// One batch job's key (core/seed_core.h's lockstep_seed of the domain, tick and ordinal).
pub fn seed(domain: u64, tick: u64, ordinal: u64) -> u64 {
    seed_c(domain, tick, ordinal)
}

/// world_identity.h's cache counts: hits, misses, slabs.
pub fn id_cache_counts() -> (u64, u64, u32) {
    let (mut hits, mut misses, mut slabs) = (0u64, 0u64, 0 as c_uint);
    let _ = id_cache_counts_c(&mut hits, &mut misses, &mut slabs);
    (hits, misses, slabs)
}

/// native_gate_path_parallel is on (path_parallel.h).
pub fn path_parallel_on() -> bool {
    path_parallel_on_c() != 0
}

/// path_parallel.h records the batch for RunPass's barrier wait; false when it could not.
pub fn path_parallel_record(payload: Address) -> bool {
    path_parallel_record_c(payload.as_c().cast()) != 0
}

/// A Lua method may act now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C arming (c_kept.h): its answer.
pub fn arm() -> i32 {
    arm_c()
}

/// C's travel_queue_impl: the parts as arguments (tests).
#[allow(clippy::too_many_arguments)]
fn queue_impl_c(
    queue: Option<QueueFn>,
    job_thunk: *const c_void,
    body: *const c_void,
    tls: *mut u8,
    manager: *mut c_void,
    callback: *mut c_void,
    payload: *mut c_void,
    category: c_uint,
    priority: c_uint,
) -> c_int {
    let calls = X4Calls { job_thunk: Address::new(job_thunk as usize), body: Address::new(body as usize) };
    apply_queue(
        queue.expect("travel_determinism: X4's queue"),
        calls,
        Address::new(tls as usize),
        Address::new(manager as usize),
        Address::new(callback as usize),
        Address::new(payload as usize),
        category,
        priority,
    )
}

/// C's travel_queue, called by X4 through thunk slot TRAVEL_SLOT: the pathing thread's X4 block, X4's queue, job
/// thunk and batch job.
fn queue_c(
    manager: *mut c_void,
    callback: *mut c_void,
    payload: *mut c_void,
    category: c_uint,
    priority: c_uint,
) -> c_int {
    let tls_block = read_tls_block();
    let queue = Address::new(queue_address_c() as usize)
        .as_c_fn::<QueueFn>()
        .expect("travel_determinism: X4's queue");
    let calls = X4Calls {
        job_thunk: Address::new(job_thunk_address_c() as usize),
        body: Address::new(batch_job_address_c() as usize),
    };
    apply_queue(
        queue,
        calls,
        tls_block,
        Address::new(manager as usize),
        Address::new(callback as usize),
        Address::new(payload as usize),
        category,
        priority,
    )
}

x4::c_api! {
    module "determinism/navigation/travel_determinism" prefix x4td;
    state {
        travel_original: [u64; 2] = STATE.original;
        travel_patched: [u64; 2] = STATE.patched;
        travel_site_patched: [c_int; 2] = STATE.site_patched;
        travel_installed: c_int = STATE.installed;
        travel_restored: c_int = STATE.restored;
        travel_active: Volatile<c_long> = STATE.active;
        travel_tick: u64 = STATE.tick;
        travel_passes: u64 = STATE.passes;
        travel_batches: u64 = STATE.batches;
        travel_pass_agents: u64 = STATE.pass_agents;
        travel_unmapped: u64 = STATE.unmapped;
        travel_pass_hash: u64 = STATE.pass_hash;
        travel_last_us: u64 = STATE.last_us;
        travel_max_us: u64 = STATE.max_us;
        travel_ordinal: c_uint = STATE.ordinal;
        travel_forwarded: Volatile<i64> = STATE.forwarded;
        travel_failures: Volatile<i64> = STATE.failures;
        travel_stage: *const c_char = STATE.stage;
        travel_first_qpc: u64 = STATE.first_qpc;
        travel_last_qpc: u64 = STATE.last_qpc;
        travel_rel_pre_us: u64 = STATE.rel_pre_us;
        travel_rel_wait_us: u64 = STATE.rel_wait_us;
        travel_rel_post_us: u64 = STATE.rel_post_us;
        travel_head_us: u64 = STATE.head_us;
        travel_span_us: u64 = STATE.span_us;
        travel_tail_us: u64 = STATE.tail_us;
        travel_sum_pre_us: u64 = STATE.sum_pre_us;
        travel_sum_wait_us: u64 = STATE.sum_wait_us;
        travel_sum_post_us: u64 = STATE.sum_post_us;
        travel_sum_head_us: u64 = STATE.sum_head_us;
        travel_sum_span_us: u64 = STATE.sum_span_us;
        travel_sum_tail_us: u64 = STATE.sum_tail_us;
        travel_sum_pass_us: u64 = STATE.sum_pass_us;
        travel_sum_post_part_us: [u64; 6] = STATE.sum_post_part_us;
        travel_last_post_part_us: [u64; 6] = STATE.last_post_part_us;
        travel_sum_pre_part_us: [u64; 7] = STATE.sum_pre_part_us;
        travel_last_pre_part_us: [u64; 7] = STATE.last_pre_part_us;
    }
    functions {
        fn travel_join_timing(entered: u64, released: u64, joined: u64, left: u64) =
            count_join(entered, released, joined, left);
        fn travel_post_timing(at: *const LargeInteger) = count_post(x4::c::refer_slice(at, POST_PARTS + 1));
        fn travel_pre_timing(at: *const LargeInteger) = count_pre(x4::c::refer_slice(at, PRE_PARTS + 1));
        fn travel_join_row(min_us: u64, out: *mut c_char, capacity: usize) -> c_int =
            write_join_row(&mut Row::begin_c(out, capacity), min_us);
        fn travel_status(out: *mut c_char, capacity: usize) -> c_int = write_status(&mut Row::begin_c(out, capacity));
        fn travel_queue_impl(queue: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_uint, c_uint) -> c_int>,
            job_thunk: *const c_void, body: *const c_void, tls: *mut u8, mgr: *mut c_void, cb: *mut c_void,
            payload: *mut c_void, cat: c_uint, prio: c_uint) -> c_int =
            queue_impl_c(queue, job_thunk, body, tls, mgr, cb, payload, cat, prio);
        fn travel_queue(mgr: *mut c_void, cb: *mut c_void, payload: *mut c_void, cat: c_uint, prio: c_uint) -> c_int =
            queue_c(mgr, cb, payload, cat, prio);
    }
    lua {
        lua_travel_determinism = lua_export::travel_determinism;
        lua_path_join_row = lua_export::path_join_row;
        lua_travel_determinism_status = lua_export::travel_determinism_status;
    }
    imports {
        fn saved_id_c(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn fnv_word_c(hash: u64, word: u64) -> u64 = "path_det_fnv(hash, &word, 8)";
        fn seed_c(domain: u64, tick: u64, ordinal: u64) -> u64 = "lockstep_seed(domain, tick, ordinal, 0, 0, 0)";
        fn id_cache_counts_c(hits: &mut u64, misses: &mut u64, slabs: &mut c_uint) -> c_int =
            "(world_id_cache_counts(hits, misses, slabs), 0)";
        fn path_parallel_on_c() -> c_int = "ppar_on()";
        fn path_parallel_record_c(payload: *mut c_void) -> c_int = "ppar_record(payload)";
        fn queue_address_c() -> *mut u8 = "X4P(TRAVEL_QUEUE)";
        fn job_thunk_address_c() -> *mut u8 = "X4P(TRAVEL_JOB_THUNK)";
        fn batch_job_address_c() -> *mut u8 = "X4P(TRAVEL_BATCH_JOB)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn arm_c() -> c_int = "travel_arm()";
    }
    constants {
        TRAVEL_PRE_PARTS = PRE_PARTS;
        TRAVEL_POST_PARTS = POST_PARTS;
        TRAVEL_DOMAIN = DOMAIN;
        PATH_DET_CAPACITY = CAPACITY;
    }
    c_includes {
        "determinism/navigation/travel_determinism/c_kept_pins.h";
        "determinism/navigation/travel_determinism/c_kept.h";
    }
}
