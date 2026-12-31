//! Arming (gate.area_jobs(1), UI thread, once the pilot modules know the image): each site whose pins match goes
//! through our filter by its stub on the slots' near page (C's areaj_arm); deferral turned on or off after it
//! (gate.area_jobs_defer, C's areaj_defer_set).
use x4::CText;

use super::state::STATE;
use super::types::{PROBE_SITE, SITES};
use super::{c_api, probe_scans, saves_note};
use crate::perf::probe_helpers;

/// Why a site is not in: its pins differ (C's areaj_pin_why).
const PIN_WHY: [CText; SITES] =
    [CText::of(c"pin_area"), CText::of(c"pin_construction"), CText::of(c"pin_probe")];
/// Why a site is not in: its call site is not X4's (C's areaj_site_why).
const SITE_WHY: [CText; SITES] =
    [CText::of(c"site_area"), CText::of(c"site_construction"), CText::of(c"site_probe")];

/// Sites in (C's areaj_installed_count).
pub fn installed_count() -> i32 {
    (0..SITES).filter(|&i| c_api::site_installed(i)).count() as i32
}

/// Every site in (or it was): true (C's areaj_arm).
pub fn sites_arm() -> bool {
    if installed_count() == SITES as i32 {
        return true;
    }
    if c_api::native_base().is_null() {
        STATE.why.set(CText::of(c"no_image"));
        return false;
    }
    // The slots' near page is made by whichever module needs it first.
    if !c_api::slots_page_ready() {
        STATE.why.set(CText::of(c"page"));
        return false;
    }
    STATE.why.set(CText::of(c"-"));
    for (i, (pin_why, site_why)) in PIN_WHY.iter().zip(SITE_WHY.iter()).enumerate() {
        if c_api::site_installed(i) {
            continue;
        }
        if !c_api::site_pin_ok(i) {
            STATE.why.set(*pin_why);
            continue;
        }
        if c_api::site_install(i) {
            c_api::site_installed_set(i, true);
        } else {
            STATE.why.set(*site_why);
        }
    }
    if c_api::site_installed(PROBE_SITE) {
        probe_helpers::install(c_api::site_body(PROBE_SITE));
    }
    installed_count() == SITES as i32
}

/// gate.area_jobs_defer(on), after gate.area_jobs(1): true when the post sites of the area job and of a probe's scan are
/// ours and PostEvent is the known one (on), or deferral is off (C's areaj_defer_set).
pub fn defer_set(on: bool) -> bool {
    saves_note::saves_forget(); // a session before this one asked for them
    if !on {
        STATE.defer_on.set(0);
        return true;
    }
    let answers = x4::require::pin_ok(&x4::data::event_source::function::POST_EVENT);
    if installed_count() != SITES as i32 || !answers || !c_api::post_install() {
        return false;
    }
    if !probe_scans::post_set(true) {
        STATE.defer_why.set(CText::of(c"probe_post"));
        return false;
    }
    STATE.defer_on.set(1);
    true
}
