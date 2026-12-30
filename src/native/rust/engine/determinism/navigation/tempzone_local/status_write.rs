//! The tempzone_local_status row (C's tzl_status).
use x4::{Ordering, Row};

use super::entries_install::intact;
use super::holds;
use super::state::STATE;
use super::types::{CALLERS, Caller, Finder};

/// The callers' names in the row, by caller.
const CALLER_NAMES: [&str; CALLERS] = ["zone_at", "map", "route", "plot", "other", "objective", "findmake"];

/// Own creates of one caller.
fn creates(caller: Caller) -> i64 {
    STATE.counts.local_creates[caller.value() as usize].load(Ordering::SeqCst)
}

/// Courses' zones found for one finder.
fn found(finder: Finder) -> i64 {
    STATE.counts.found[finder.value() as usize].load(Ordering::SeqCst)
}

/// installed intact on why sector=zone_at:N,objective:N refused=map:N,route:N,plot:N x4=findmake:N,other:N stamps
/// found=zone_at:N,objective:N sim course=<sector hex>/<n> last=<caller>@<tick>, in C's order; then those of `holds`.
pub fn status_write(row: &mut Row<'_>) {
    let last = STATE.counts.last_caller.load(Ordering::SeqCst);
    row.int("installed", STATE.installed.raw());
    row.int("intact", i32::from(intact()));
    row.int("on", STATE.on.load(Ordering::SeqCst));
    row.ctext("why", STATE.why.get());
    row.key("sector");
    row.append_text("zone_at:").append_i64(creates(Caller::ZONE_AT));
    row.append_text(",objective:").append_i64(creates(Caller::OBJECTIVE));
    row.key("refused");
    row.append_text("map:").append_i64(creates(Caller::MAP));
    row.append_text(",route:").append_i64(creates(Caller::ROUTE));
    row.append_text(",plot:").append_i64(creates(Caller::PLOT));
    row.key("x4");
    row.append_text("findmake:").append_i64(creates(Caller::FINDMAKE));
    row.append_text(",other:").append_i64(creates(Caller::OTHER));
    row.i64("stamps", STATE.counts.stamps_skipped.load(Ordering::SeqCst));
    row.key("found");
    row.append_text("zone_at:").append_i64(found(Finder::ZONE_AT));
    row.append_text(",objective:").append_i64(found(Finder::FINDMAKE));
    row.i64("sim", STATE.counts.sim_creates.load(Ordering::SeqCst));
    row.key("course");
    row.append_hex_u64(STATE.course_sector.load(Ordering::SeqCst) as u64);
    row.append_text("/").append_i64(STATE.course_sequence.load(Ordering::SeqCst));
    row.key("last");
    let name = usize::try_from(last).ok().and_then(|i| CALLER_NAMES.get(i)).copied().unwrap_or("-");
    row.append_text(name);
    row.append_text("@").append_i64(STATE.counts.last_tick.load(Ordering::SeqCst));
    holds::fields(row);
}
