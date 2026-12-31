//! The request of an area job or of a probe's scan (MoveWorker, simulation thread): queued on X4's job threads with its
//! post kept for the tick T + `ticks`, or run at once (C's areaj_defer): with a full table, a refused QueueJob or a
//! request outside an admitted frame, as before.
use x4::{Address, Ordering};

use super::c_api::{self, QueueFn};
use super::state::STATE;
use super::types::{JOB_FREE, JOB_QUEUED, PAYLOAD_BYTES};
use super::{keys_compute, posts_apply};

/// A request may be deferred: deferral on, the post site ours, an admitted frame on the UI thread (C's
/// areaj_live_request; its reads in C's order).
pub fn request_live() -> bool {
    STATE.defer_on.get() != 0
        && STATE.post_installed.get() != 0
        && c_api::session_active() != 0
        && c_api::boot_phase() == 3
        && x4::os::thread_id() == c_api::ui_thread()
}

/// The request, its post due `ticks` after it: (true, key) when queued; (false, key) when it runs at once with `key`
/// (0: not live, the place in the tick not taken yet) (C's areaj_defer).
pub fn request_defer(
    queue: Option<QueueFn>,
    mgr: Address,
    callback: Address,
    payload: Address,
    cat: u32,
    prio: u32,
    ticks: u64,
) -> (bool, u64) {
    if !request_live() {
        return (false, 0);
    }
    let (key, ordinal) = keys_compute::key_compute();
    let tick = c_api::issued_tick();
    let free = STATE.jobs.iter().find(|job| posts_apply::state_read(job) == JOB_FREE);
    let Some(job) = free else {
        STATE.full.set(STATE.full.get() + 1);
        return (false, key);
    };
    job.tick.set(tick);
    job.ordinal.set(ordinal);
    job.key.set(key);
    job.hash.set(0);
    job.us.set(0);
    job.callback.set(callback);
    job.release.set(tick.wrapping_add(ticks));
    job.payload.set(payload.load_plain::<[u8; PAYLOAD_BYTES]>());
    let mut queued = [0u8; PAYLOAD_BYTES];
    queued[..8].copy_from_slice(&c_api::job_address(job).value().to_le_bytes());
    job.queued_payload.set(queued);
    job.sector.set(Address::NULL);
    job.event.set(Address::NULL);
    job.time.set(0.0);
    job.posted.set(0);
    job.state.swap(JOB_QUEUED, Ordering::SeqCst);
    let queued_at = c_api::job_queued_payload(job);
    if c_api::queue_call(queue, mgr, c_api::background_callback(), queued_at, cat, prio) < 0 {
        job.state.swap(JOB_FREE, Ordering::SeqCst);
        return (false, key);
    }
    STATE.deferred.set(STATE.deferred.get() + 1);
    (true, key)
}
