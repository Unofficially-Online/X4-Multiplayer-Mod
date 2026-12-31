//! The three QueueJob calls come here (C's areaj_queue / areaj_queue_impl, simulation thread): a site's own job
//! runs at once on the asking thread (the area job and a probe's scan are deferred when they can be); anything else
//! goes to X4's queue as X4 queues it.
use x4::data::job_payload;
use x4::{Address, Ordering};

use super::c_api::{self, QueueFn};
use super::state::STATE;
use super::types::{AREA_SITE, DEFER_TICKS, PROBE_SITE, SITES};
use super::{defer_resolve, jobs_apply, keys_compute, probe_scans};
use crate::perf::probe_helpers;

/// The site whose job this is: its callback is the site's thunk and the payload {object, body, ...} carries an
/// object and the site's body (C's areaj_site_of; the payload read guarded).
fn site_find(callback: Address, payload: Address) -> Option<usize> {
    if callback.is_null() || payload.is_null() {
        return None;
    }
    let object = payload.read::<Address>()?;
    let body = payload.offset(job_payload::proposed::BODY).read::<Address>()?;
    if object.is_null() {
        return None;
    }
    (0..SITES).find(|&i| {
        c_api::site_installed(i) && callback == c_api::site_thunk(i) && body == c_api::site_body(i)
    })
}

/// One QueueJob call (C's areaj_queue_impl): X4's answer for a forwarded job, else 0.
pub fn request_filter(
    queue: Option<QueueFn>,
    tls: Address,
    mgr: Address,
    callback: Address,
    payload: Address,
    cat: u32,
    prio: u32,
) -> i32 {
    let site = if tls.is_null() { None } else { site_find(callback, payload) };
    let Some(site) = site else {
        STATE.forwarded.fetch_add(1, Ordering::SeqCst);
        return c_api::queue_call(queue, mgr, callback, payload, cat, prio);
    };
    // The area job and a probe's scan off the simulation thread (request_defer); else at once.
    let is_plays_probe = site == PROBE_SITE && defer_resolve::request_live();
    let mut key = 0;
    if site == AREA_SITE || is_plays_probe && probe_scans::is_on() {
        let ticks = if site == AREA_SITE { DEFER_TICKS } else { probe_scans::TICKS };
        let (deferred, request_key) =
            defer_resolve::request_defer(queue, mgr, callback, payload, cat, prio, ticks);
        key = request_key;
        if deferred {
            if is_plays_probe {
                probe_scans::note(true);
            }
            return 0;
        }
    }
    // The probe's scan: its event now, its number from a job thread (not with a test's job in its place).
    if site == PROBE_SITE && STATE.job_test.get().is_none() {
        if key == 0 {
            key = keys_compute::key_compute().0;
        }
        let to_x4 = |job, own| {
            let _ = c_api::queue_call(queue, mgr, job, own, cat, prio);
        };
        if probe_helpers::ask(payload, tls, key, to_x4) {
            c_api::site_inlined_count(site);
            return 0;
        }
    }
    let started = x4::os::performance_counter();
    // A job that broke off has run in part: it is not queued a second time, only counted.
    let ran = if key != 0 {
        jobs_apply::job_run_inline(callback, payload, tls, key)
    } else {
        job_run_next(callback, payload, tls)
    };
    if is_plays_probe {
        probe_scans::row_at_once(c_api::issued_tick(), jobs_apply::us_since(started), ran);
    }
    if ran {
        c_api::site_inlined_count(site);
    } else {
        STATE.failed.fetch_add(1, Ordering::SeqCst);
    }
    0
}

/// The job at once with the next key of the tick (C's areaj_run): true when it ran.
fn job_run_next(callback: Address, payload: Address, tls: Address) -> bool {
    if tls.is_null() {
        return false;
    }
    jobs_apply::job_run_inline(callback, payload, tls, keys_compute::key_compute().0)
}
