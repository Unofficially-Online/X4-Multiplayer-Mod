//! The AREA_JOBS status row (C's areaj_status): sites in, inlined per site, forwarded and failed jobs, deferral,
//! releases, waits, jobs answered at a save, a full table, kept posts, broken-off deferred jobs.
use x4::Ordering;
use x4::Row;
use x4::c::c_int;

use super::state::STATE;
use super::types::SITES;
use super::{c_api, posts_apply, probe_scans, sites_arm};

/// The row; its length (C's status_length).
pub fn status_write(row: &mut Row<'_>) -> c_int {
    row.key("installed");
    row.append_int(sites_arm::installed_count());
    row.append_text("/");
    row.append_uint(SITES as u32);
    row.ctext("why", STATE.why.get());
    row.key("inlined");
    row.append_i64(c_api::site_inlined(0));
    row.append_text("/");
    row.append_i64(c_api::site_inlined(1));
    row.append_text("/");
    row.append_i64(c_api::site_inlined(2));
    row.i64("forwarded", STATE.forwarded.load(Ordering::Relaxed));
    row.i64("failed", STATE.failed.load(Ordering::Relaxed));
    row.key("defer");
    row.append_int(STATE.defer_on.get());
    row.append_text(":");
    row.append_int(STATE.post_installed.get());
    row.append_text(":");
    row.append_ctext(STATE.defer_why.get());
    row.u64("deferred", STATE.deferred.get());
    row.u64("released", STATE.released.get());
    row.uint("in_flight", posts_apply::in_flight());
    row.key("waits");
    row.append_u64(STATE.waits.get());
    row.append_text(":");
    row.append_u64(STATE.wait_us.get());
    row.append_text(":");
    row.append_u64(STATE.wait_max_us.get());
    row.u64("at_save", STATE.at_save.get());
    row.u64("full", STATE.full.get());
    row.i64("kept", STATE.posts_kept.load(Ordering::Relaxed));
    row.i64("bg_failed", STATE.bg_failed.load(Ordering::Relaxed));
    probe_scans::fields(row);
    row.length()
}
