//! Running a job with a job thread's context (C's areaj_run_keyed, areaj_exec, areaj_bg): X4's thread block gets
//! game time 0, the published view and the job's random stream for the call, and its own values back after it
//! (also when the job breaks off); an access violation in the job is answered "did not run".
use x4::data::{job_payload, spatial_query, thread_state};
use x4::guard::{self, Filter};
use x4::{Address, Ordering};

use super::c_api;
use super::state::{CURRENT, STATE};
use super::types::{
    JOB_DONE, JOB_FAILED, Job, PAYLOAD_BYTES, PROBE_SITE, RESULT_BYTES, RESULT_FLAG_BYTES,
    RESULT_TRANSFORM_AT,
};
use crate::perf::pipe_events::as_move_worker;

/// The thread block's values a job's context replaces: game time, previous game time, random word, view.
struct Saved {
    /// The game time (thread block +GAME_TIME).
    time: u64,
    /// The previous game time (+PREVIOUS_TIME).
    previous: u64,
    /// The random word (+RNG_STATE).
    rng: u64,
    /// The view selector (+VIEW_SELECTOR).
    view: u32,
}

/// The thread block's values before the job (C's four memcpy in its order: time, previous, rng, view).
fn context_read(tls: Address) -> Saved {
    Saved {
        time: tls.offset(thread_state::GAME_TIME).load_plain::<u64>(),
        previous: tls.offset(thread_state::PREVIOUS_TIME).load_plain::<u64>(),
        rng: tls.offset(thread_state::RNG_STATE).load_plain::<u64>(),
        view: tls.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>(),
    }
}

/// A JobThread's context: no synced game time, the published view, the job's stream (C's order).
fn context_set(tls: Address, key: u64) {
    tls.offset(thread_state::GAME_TIME).store_plain::<u64>(0);
    tls.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(0);
    tls.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(0);
    tls.offset(thread_state::RNG_STATE).store_plain::<u64>(key);
}

/// The thread block's own values back (C's __finally order: time, previous, view, rng).
fn context_restore(tls: Address, saved: &Saved) {
    tls.offset(thread_state::GAME_TIME).store_plain::<u64>(saved.time);
    tls.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(saved.previous);
    tls.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(saved.view);
    tls.offset(thread_state::RNG_STATE).store_plain::<u64>(saved.rng);
}

/// `run` with a job thread's context and the stream `key` on this thread, whose X4 thread block is `tls`: true
/// when it ran to its end.
pub fn in_job_context(tls: Address, key: u64, run: impl FnOnce()) -> bool {
    if tls.is_null() {
        return false;
    }
    let saved = context_read(tls);
    guard::catch(Filter::AccessViolation, || {
        guard::finally(
            || {
                context_set(tls, key);
                run();
            },
            || context_restore(tls, &saved),
        )
    })
    .is_ok()
}

/// A site's job at once on the asking thread with a job thread's context, keyed (C's areaj_run_keyed): true
/// when it ran. The callback is the test's when one is set (C chose it at the call).
pub fn job_run_inline(callback: Address, payload: Address, tls: Address, key: u64) -> bool {
    in_job_context(tls, key, || c_api::job_call(callback, payload))
}

/// `run` on the main thread behind a step, as X4's step itself would do it: at its game time, on the thread that
/// X4's lists of listeners want, its dice from `key`.
pub fn at_step(tls: Address, now: f64, key: u64, run: impl FnOnce()) {
    if tls.is_null() {
        return run();
    }
    let saved = context_read(tls);
    guard::finally(
        || {
            tls.offset(thread_state::GAME_TIME).store_plain::<f64>(now);
            tls.offset(thread_state::RNG_STATE).store_plain::<u64>(key);
            as_move_worker(run);
        },
        || context_restore(tls, &saved),
    );
}

/// The query's result for the rows: its two flags and the transform the tries found, not the padding between
/// them (C's areaj_result_hash, FNV-1a; 0 when the query is NULL or unreadable).
pub fn result_hash(query: Address) -> u64 {
    if query.is_null() {
        return 0;
    }
    let Some(bytes) = query.offset(spatial_query::proposed::RESULT).read::<[u8; RESULT_BYTES]>() else {
        return 0;
    };
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (i, byte) in bytes.iter().enumerate() {
        if !(RESULT_FLAG_BYTES..RESULT_TRANSFORM_AT).contains(&i) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The job is a probe's scan: X4's callback of it says so.
pub fn is_probe(job: &Job) -> bool {
    job.callback.get() == c_api::site_thunk(PROBE_SITE)
}

/// Microseconds since the performance counter read `started`.
pub fn us_since(started: i64) -> u32 {
    let ended = x4::os::performance_counter();
    let frequency = x4::os::performance_frequency();
    if frequency != 0 { (ended.wrapping_sub(started).wrapping_mul(1_000_000) / frequency) as u32 } else { 0 }
}

/// A word of a payload copy (C's memcpy of 8 bytes at `at`).
fn payload_word(payload: &[u8; PAYLOAD_BYTES], at: usize) -> Address {
    let mut word = [0u8; 8];
    word.copy_from_slice(&payload[at..at + 8]);
    Address::new(usize::from_le_bytes(word))
}

/// On the job thread (tls: its X4 thread block): the body with the request's context, its result kept, then
/// X4's thunk with a no-op body for the cleanup: the payload's completion, the query's release (C's areaj_exec).
pub fn job_run(job: &'static Job, tls: Address) -> bool {
    if tls.is_null() {
        return false;
    }
    let payload = job.payload.get();
    let query = payload_word(&payload, 0);
    let body = payload_word(&payload, job_payload::proposed::BODY);
    let saved = context_read(tls);
    guard::catch(Filter::AccessViolation, || {
        guard::finally(
            || {
                context_set(tls, job.key.get());
                CURRENT.set(c_api::job_address(job));
                c_api::body_call(body, query);
                // A probe's scan leaves nothing in its query: the rows have the event's word (probe_scans::result_keep).
                if !is_probe(job) {
                    job.hash.set(result_hash(query));
                    let result = if query.is_null() {
                        None
                    } else {
                        query.offset(spatial_query::proposed::RESULT).read::<[u8; RESULT_BYTES]>()
                    };
                    job.result.set(result.unwrap_or([0; RESULT_BYTES]));
                }
                CURRENT.set(Address::NULL);
                let mut cleanup = job.payload.get();
                let noop = c_api::noop_body().value().to_le_bytes();
                let body_at = job_payload::proposed::BODY;
                cleanup[body_at..body_at + 8].copy_from_slice(&noop);
                c_api::job_call_with(job.callback.get(), &mut cleanup);
            },
            || {
                CURRENT.set(Address::NULL);
                context_restore(tls, &saved);
            },
        )
    })
    .is_ok()
}

/// QueueJob's callback on a job thread: payload copy +0 = the job (C's areaj_bg); its time, then its state.
pub fn job_run_queued(payload: Address) {
    let at = payload.load_plain::<Address>();
    if at.is_null() {
        return;
    }
    let job = c_api::job_at(at).expect("areaj_bg job");
    let tls = x4::tls::x4_block();
    let started = x4::os::performance_counter();
    let slow_ms = STATE.slow_ms.get();
    if slow_ms != 0 {
        x4::thread::sleep(slow_ms);
    }
    let ok = job_run(job, tls);
    job.us.set(us_since(started));
    if !ok {
        STATE.bg_failed.fetch_add(1, Ordering::SeqCst);
    }
    job.state.swap(if ok { JOB_DONE } else { JOB_FAILED }, Ordering::SeqCst);
}
