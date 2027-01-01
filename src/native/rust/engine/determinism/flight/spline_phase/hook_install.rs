//! The entry hook, shared by the rows and the phase, installed once on the UI thread before the first admitted
//! frame: the state checked, the pins, both entries X4's, the queues' places taken, the page found and written,
//! the counts zeroed, both entries switched (C: scw_install).
use core::ffi::CStr;

use x4::data::spline_calculator::global::{ROUTE_QUEUE_COUNT, ROUTE_QUEUE_LOCK};
use x4::data::spline_calculator::global::{STEER_QUEUE_COUNT, STEER_QUEUE_LOCK};
use x4::image::address;
use x4::os::{performance_frequency, thread_id};
use x4::{CText, Ordering};

use crate::determinism::flight::dock_pause;

use super::c_api::{self, QueuePlaces};
use super::entry_install::switch_entries;
use super::page_write::{find_page, page_ok, write_page};
use super::site_verify::{entries_state, owned, pins_ok};
use super::state::STATE;
use super::{ways, ways_kept};

/// Refused at `why`: the stage named; false.
fn refuse(why: &'static CStr) -> bool {
    STATE.watch.stage.set(CText::of(why));
    false
}

/// Install the hook; an installed hook answers whether it is still ours.
pub fn install() -> bool {
    if STATE.installed.is_set() {
        return owned();
    }
    if c_api::stats_active() == 0
        || c_api::stats_issued() != 0
        || (c_api::boot_mode() != 0 && c_api::boot_phase() != 0)
        || thread_id() != c_api::ui_thread()
    {
        return refuse(c"state");
    }
    if !pins_ok() {
        return refuse(c"pins");
    }
    if entries_state() != 0 {
        return refuse(c"entry");
    }
    STATE.qpc_hz.set(performance_frequency());
    STATE.queues.set(QueuePlaces {
        route_lock: address(ROUTE_QUEUE_LOCK.rva),
        route_count: address(ROUTE_QUEUE_COUNT.rva),
        steer_lock: address(STEER_QUEUE_LOCK.rva),
        steer_count: address(STEER_QUEUE_COUNT.rva),
    });
    if STATE.page.get().is_null() {
        STATE.page.set(find_page());
    }
    if STATE.page.get().is_null() || !write_page() || !page_ok() {
        return refuse(c"page");
    }
    let w = &STATE.watch;
    for count in [&w.failures, &w.in_frame_calls, &w.calls, &STATE.obs.sorted, &STATE.obs.reordered] {
        count.store(0, Ordering::SeqCst);
    }
    ways::clear();
    ways_kept::clear();
    dock_pause::forget();
    STATE.restored.set(false);
    if !switch_entries(true) {
        return refuse(c"busy");
    }
    STATE.installed.set(true);
    STATE.watch.stage.set(CText::of(c"armed"));
    true
}
