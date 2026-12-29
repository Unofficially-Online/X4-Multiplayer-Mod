//! The deferred area job's one post: kept on the job thread while its body runs (C's areaj_post), made by the
//! main thread at the gate tick it is due, in request order, after waiting for the job if needed (C's
//! areaj_release), or behind its own step in a save's window; the post source's reference let go as the body does
//! (C's areaj_sector_release).
use x4::data::{component, sector};
use x4::{Address, CText, Ordering};

use super::c_api;
use super::rows_write;
use super::state::{CURRENT, STATE};
use super::types::{JOB_FAILED, JOB_FREE, JOB_QUEUED, Job, JobRow};
use crate::perf::probe_helpers;

/// The post source's reference state while handed out (component reference_state; 1 -> 2 when handed out).
const REFERENCE_HANDED_OUT: i32 = 2;
/// The post source's reference state once its last reference went (the body's own release writes it).
const REFERENCE_RELEASED: i32 = 3;

/// A job's state as C reads it (InterlockedCompareExchange(&state, 0, 0), a sequentially consistent load).
pub fn state_read(job: &Job) -> i32 {
    job.state.load(Ordering::SeqCst)
}

/// The body's post (its call site goes through the kept C page): kept while a deferred job runs on this thread,
/// with a reference on the source (the body lets its own go after the post), else X4's (C's areaj_post).
pub fn post_keep(sector: Address, event: Address, time: f64) {
    let at = CURRENT.get();
    let job = if at.is_null() { None } else { c_api::job_at(at) };
    let Some(job) = job.filter(|job| job.posted.get() == 0 && !sector.is_null()) else {
        c_api::post_call(sector, event, time);
        return;
    };
    sector.offset(component::REFERENCE_COUNT).increment_i32();
    job.sector.set(sector);
    job.event.set(event);
    job.time.set(time);
    job.posted.set(1);
    STATE.posts_kept.fetch_add(1, Ordering::SeqCst);
}

/// The source's reference let go as the body does: the last one marks it released and calls its release
/// (C's areaj_sector_release).
pub fn sector_release(source: Address) {
    if source.offset(component::REFERENCE_COUNT).decrement_i32() != 0 {
        return;
    }
    let state = source.offset(component::REFERENCE_STATE);
    if state.compare_exchange_i32(REFERENCE_HANDED_OUT, REFERENCE_RELEASED) != REFERENCE_HANDED_OUT {
        return;
    }
    let interface = source.offset(sector::proposed::RELEASE_INTERFACE);
    let vtable = interface.load_plain::<Address>();
    let release =
        vtable.offset(sector::proposed::slot::RELEASE_LAST_REFERENCE.offset()).load_plain::<Address>();
    c_api::release_call(interface, release);
}

/// The due job of the earliest request (tick, place), of those asked in a save's window alone with `window`;
/// None when none is due at `tick` (C's areaj_due).
fn job_due(tick: u64, window: bool) -> Option<&'static Job> {
    let mut best: Option<&'static Job> = None;
    for job in STATE.jobs.iter() {
        if state_read(job) == JOB_FREE || job.release.get() > tick || (window && !is_in_window(job)) {
            continue;
        }
        let earlier = match best {
            None => true,
            Some(b) => {
                job.tick.get() < b.tick.get()
                    || (job.tick.get() == b.tick.get() && job.ordinal.get() < b.ordinal.get())
            }
        };
        if earlier {
            best = Some(job);
        }
    }
    best
}

/// Microseconds between two performance counter reads (C's (b - a) * 1000000 / f).
fn counter_us(started: i64, ended: i64, frequency: i64) -> i64 {
    ended.wrapping_sub(started).wrapping_mul(1_000_000) / frequency
}

/// Main thread, every gate tick of an admitted session: the jobs due at `tick`, in request order, waited for,
/// then their post made (C's areaj_release). False: a job did not end in time (the gate stops, stop 259).
pub fn posts_apply(tick: u64, timeout_ms: u32) -> bool {
    while let Some(job) = job_due(tick, false) {
        let started = x4::os::performance_counter();
        let frequency = x4::os::performance_frequency();
        let started_ms = x4::net::tick_count_ms();
        let mut waited = false;
        while state_read(job) == JOB_QUEUED {
            if x4::net::tick_count_ms().wrapping_sub(started_ms) > u64::from(timeout_ms) {
                STATE.defer_why.set(CText::of(c"join_timeout"));
                return false;
            }
            waited = true;
            x4::thread::sleep(if waited && x4::net::tick_count_ms().wrapping_sub(started_ms) > 2 {
                1
            } else {
                0
            });
        }
        let ended = x4::os::performance_counter();
        let us = if waited && frequency != 0 { counter_us(started, ended, frequency) as u64 } else { 0 };
        if waited {
            STATE.waits.set(STATE.waits.get() + 1);
            STATE.wait_us.set(STATE.wait_us.get().wrapping_add(us));
            if us > STATE.wait_max_us.get() {
                STATE.wait_max_us.set(us);
            }
        }
        job_end(job, tick, us);
    }
    true
}

/// It was asked in a save's window: its post is made behind the step it was asked in.
fn is_in_window(job: &Job) -> bool {
    job.release.get() == job.tick.get()
}

/// Main thread, behind step `tick` and before anything is saved: what was asked in a save's window is answered
/// (C's areaj_settle). Such an answer in a save lacks what it speaks of, and X4 ends when it loads it.
pub fn posts_settle(tick: u64) {
    probe_helpers::settle();
    while let Some(job) = job_due(tick, true) {
        job_end(job, tick, 0);
    }
}

/// The end of a job that ran: its post, the source's reference, its row (C's areaj_end).
fn job_end(job: &Job, tick: u64, waited_us: u64) {
    let failed = state_read(job) == JOB_FAILED;
    if failed {
        STATE.failed.fetch_add(1, Ordering::SeqCst);
    }
    if job.posted.get() != 0 {
        if !failed && is_in_window(job) {
            c_api::post_now(job.sector.get(), job.event.get(), job.key.get());
        } else if !failed {
            c_api::post_call(job.sector.get(), job.event.get(), job.time.get());
        }
        sector_release(job.sector.get());
    }
    let row = JobRow {
        tick: job.tick.get(),
        release: job.release.get(),
        done_tick: tick,
        hash: job.hash.get(),
        ordinal: job.ordinal.get(),
        us: job.us.get(),
        wait_us: u32::try_from(waited_us).unwrap_or(u32::MAX),
        posted: job.posted.get() as u8,
        failed: u8::from(failed),
        result: job.result.get(),
    };
    rows_write::row_add(row);
    STATE.released.set(STATE.released.get() + 1);
    job.posted.set(0);
    job.event.set(Address::NULL);
    job.sector.set(Address::NULL);
    job.state.swap(JOB_FREE, Ordering::SeqCst);
}

/// Deferred jobs not free (C's areaj_in_flight).
pub fn in_flight() -> u32 {
    STATE.jobs.iter().map(|job| u32::from(state_read(job) != JOB_FREE)).sum()
}
