//! X4MP_PROBE_SCANS (`1`; default off, `perf::stations`: at once, as before): a new resource probe's scans run on X4's job
//! threads, as X4 has them, and not inside the step. Off until the owner of this project has said that a player's new probe
//! may show its yields that much later.
//!
//! A probe that is laid out has one scan for each resource area of its sector: how much of the area it covers, 5 to 7 ms
//! each, eleven for a sector of a busy save. X4 gives them to its job threads, and each ends with one event for the probe,
//! in whatever step the thread was done. So we had run them at their request: one step of 55 to 80 ms whenever anybody laid
//! out a probe. Now they go the area job's way (`defer_resolve`, `posts_apply`): the event is kept and posted `TICKS` steps
//! after the request, in the order of the requests, the same on every PC; a scan that is not done by then is waited for.
//!
//! WHAT A SCAN READS is its own: X4 copies the area's shape and works out the places when it makes the job, at the request.
//! The probe is held until the event is posted; X4 drops the event of a probe that is gone by then.
//! WHAT IS LATER: until the event comes the probe says that it found nothing. X4 has that wait too, of no fixed length. The
//! one mission that asks a new probe does so 3 s of the game after it was laid out.
//!
//! `probes=` in the row AREA_JOBS: scans run at once and on the job threads, in play. AREA_JOB_ROW has a row for each of
//! both, with the step (`of=probe`). History: docs/native/history/area_jobs.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{event_source, resource_probe};
use x4::{Address, Row, image, patch};

use super::rows_write;
use super::state::STATE;
use super::types::{Job, JobRow, NO_ROW};
use crate::perf::switches;

/// The switch. The host's for every PC of the game (launcher/hostswitches.py).
const SWITCH: &CStr = c"X4MP_PROBE_SCANS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The event of a scan is posted this many steps after the request.
pub const TICKS: u64 = 10;
/// The first byte and the length of X4's call at the end of the scan.
const CALL: (u8, usize) = (0xe8, 5);

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The scan's post goes through our page.
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Scans run at once, and on the job threads, in play.
static SCANS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The scans go to the job threads.
pub fn is_on() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let on = text.get(..length).is_some_and(|value| !value.is_empty() && value != b"0");
    SWITCHED.store(on.into(), Relaxed);
    on
}

/// The one post of X4's scan through our page (`posts_apply::post_keep`), where the area job's post goes, or back to X4's.
/// False: X4's call is not as known, or the page is too far away; nothing was changed.
pub fn post_set(install: bool) -> bool {
    if INSTALLED.load(Relaxed) == install {
        return true;
    }
    let page = STATE.page.get();
    if page.is_null() {
        return false;
    }
    let site = image::address(resource_probe::proposed::site::SCAN_JOB_POST_CALL.rva);
    let posts = image::address(event_source::function::POST_EVENT_DEFERRED.rva);
    let (Ok(x4s), Ok(ours)) =
        (i32::try_from(patch::rel32(site, posts)), i32::try_from(patch::rel32(site, page)))
    else {
        return false;
    };
    let (old, new) = if install { (x4s, ours) } else { (ours, x4s) };
    let to = site.offset(1);
    // The call lies across a 16-byte border; its displacement inside one line of the cache is changed in one go.
    let done = site.load_plain::<u8>() == CALL.0
        && (to.value() & 63) <= 60
        && patch::swap_code_flushing(to, old as u32, new as u32, site, CALL.1);
    if done {
        INSTALLED.store(install, Relaxed);
    }
    done
}

/// A scan of the step went to the job threads (`later`), or ran at once.
pub fn note(later: bool) {
    SCANS[usize::from(later)].fetch_add(1, Relaxed);
}

/// The scan of `job` posts `event`: how much of the area the probe covers is what the rows have of it.
pub fn result_keep(job: &Job, event: Address) {
    if event.is_null() {
        return;
    }
    let part = event.offset(resource_probe::proposed::SCAN_EVENT_FRACTION as usize).load_plain::<[u8; 4]>();
    let mut result = NO_ROW.result;
    result[..part.len()].copy_from_slice(&part);
    job.result.set(result);
    job.hash.set(x4::lockstep::mix(u32::from_le_bytes(part).into()));
}

/// The row of a scan that ran at once in the step `tick`, `us` long.
pub fn row_at_once(tick: u64, us: u32, ran: bool) {
    note(false);
    rows_write::row_add(JobRow {
        tick,
        release: tick,
        done_tick: tick,
        us,
        failed: u8::from(!ran),
        is_probe: true,
        ..NO_ROW
    });
}

/// The part of the row AREA_JOBS.
pub fn fields(row: &mut Row<'_>) {
    row.key("probes").append_u64(SCANS[0].load(Relaxed)).append_text(":").append_u64(SCANS[1].load(Relaxed));
}
