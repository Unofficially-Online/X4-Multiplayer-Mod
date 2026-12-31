//! A batch job run inline on the pathing thread (C's travel_run_inline) and the queue wrapper RunPass's two queue
//! calls reach through the thunk (C's travel_queue_impl, travel_queue).
use core::sync::atomic::Ordering;

use x4::data::{job_payload, thread_state};
use x4::guard;
use x4::{Address, CText, gate, os, tls};

use super::c_api::{JobFn, QueueFn, X4Calls, path_parallel_on, path_parallel_record, seed};
use super::orders_compute::compute_batch_order;
use super::payloads_verify::verify_payload;
use super::state::STATE;
use super::types::{DOMAIN, FNV_OFFSET, PHASE_ADMITTED};
use crate::perf::pipe_path::early;

/// The job thread context a batch job sees: X4's thread-state words saved, set, restored.
#[derive(Clone, Copy)]
struct Context {
    /// The thread's game time.
    time: u64,
    /// Its previous time.
    previous: u64,
    /// Its random word.
    rng: u64,
    /// Its view selector.
    view: u32,
}

/// The pathing thread's context words, read plainly from its X4 block.
fn read_context(tls_block: Address) -> Context {
    Context {
        time: tls_block.offset(thread_state::GAME_TIME).load_plain::<u64>(),
        previous: tls_block.offset(thread_state::PREVIOUS_TIME).load_plain::<u64>(),
        rng: tls_block.offset(thread_state::RNG_STATE).load_plain::<u64>(),
        view: tls_block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>(),
    }
}

/// A new pass at this tick: its counters reset and its first QPC taken.
fn apply_new_pass() {
    STATE.tick.set(early::tick());
    STATE.ordinal.set(0);
    STATE.pass_agents.set(0);
    STATE.pass_hash.set(FNV_OFFSET);
    STATE.passes.bump();
    STATE.first_qpc.set(os::performance_counter() as u64);
}

/// Run `job` on `payload` here, as a JobThread would (no TLS game time, the published view, a key per batch): the
/// batch's order hashed first. False (nothing has run) without X4's block or when the batch cannot be hashed.
pub fn apply_inline(job: JobFn, payload: Address, tls_block: Address) -> bool {
    if tls_block.is_null() {
        STATE.stage.set(CText::of(c"tls"));
        return false;
    }
    if early::tick() != STATE.tick.get() {
        apply_new_pass();
    }
    let batch = payload.offset(job_payload::proposed::BATCH).load_plain::<Address>();
    let Some((hash, agents, unmapped)) = compute_batch_order(batch, STATE.pass_hash.get()) else {
        STATE.stage.set(CText::of(c"batch"));
        return false;
    };
    let ordinal = STATE.ordinal.get().wrapping_add(1);
    STATE.ordinal.set(ordinal);
    let key = seed(DOMAIN, early::tick(), u64::from(ordinal));
    let saved = read_context(tls_block);
    let start = os::performance_counter();
    guard::finally(
        || {
            // A JobThread never syncs TLS game time and reads the published view.
            tls_block.offset(thread_state::GAME_TIME).store_plain::<u64>(0);
            tls_block.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(0);
            tls_block.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(early::view());
            tls_block.offset(thread_state::RNG_STATE).store_plain::<u64>(key);
            job(payload.as_c().cast(), core::ptr::null_mut());
        },
        || {
            tls_block.offset(thread_state::GAME_TIME).store_plain::<u64>(saved.time);
            tls_block.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(saved.previous);
            tls_block.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(saved.view);
            tls_block.offset(thread_state::RNG_STATE).store_plain::<u64>(saved.rng);
        },
    );
    let end = os::performance_counter();
    let frequency = os::performance_frequency();
    let us =
        if frequency != 0 { (end.wrapping_sub(start).wrapping_mul(1_000_000) / frequency) as u64 } else { 0 };
    if ordinal == 1 {
        STATE.last_us.set(0);
    }
    STATE.last_us.set(STATE.last_us.get().wrapping_add(us));
    if STATE.last_us.get() > STATE.max_us.get() {
        STATE.max_us.set(STATE.last_us.get());
    }
    STATE.last_qpc.set(end as u64);
    STATE.pass_hash.set(hash);
    STATE.pass_agents.set(STATE.pass_agents.get().wrapping_add(agents));
    STATE.unmapped.set(STATE.unmapped.get().wrapping_add(unmapped));
    STATE.batches.bump();
    STATE.stage.set(CText::of(c"done"));
    true
}

/// One of RunPass's queue calls: a batch job of an admitted frame runs inline (or is recorded for path_parallel);
/// any other job, or a batch that cannot run inline, goes to X4's `queue`. 0 when it ran here.
#[allow(clippy::too_many_arguments)]
pub fn apply_queue(
    queue: QueueFn,
    calls: X4Calls,
    tls_block: Address,
    manager: Address,
    callback: Address,
    payload: Address,
    category: u32,
    priority: u32,
) -> i32 {
    let forward =
        || queue(manager.as_c().cast(), callback.as_c().cast(), payload.as_c().cast(), category, priority);
    if STATE.active.load(Ordering::SeqCst) == 0
        || !gate::active()
        || gate::boot_phase() != PHASE_ADMITTED
        || callback.value() != calls.job_thunk.value()
        || !verify_payload(payload, calls.body)
    {
        STATE.forwarded.fetch_add(1, Ordering::SeqCst);
        return forward();
    }
    // native_gate_path_parallel: only recorded here, run from RunPass's barrier wait (path_parallel.h).
    if path_parallel_on() {
        return if path_parallel_record(payload) { 0 } else { forward() };
    }
    // Nothing has run if inlining refuses; the job is then queued natively.
    let job = callback.as_c_fn::<JobFn>().expect("travel_determinism: the batch job");
    if !apply_inline(job, payload, tls_block) {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return forward();
    }
    0
}

/// The pathing thread's X4 block: slot 0 of its TEB slot array (NULL without one), by plain loads as C's.
pub fn read_tls_block() -> Address {
    let slots = tls::slot_array();
    if slots.is_null() { Address::NULL } else { slots.load_plain::<Address>() }
}
