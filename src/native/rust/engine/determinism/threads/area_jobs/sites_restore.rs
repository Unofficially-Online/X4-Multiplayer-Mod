//! The stop (players/input/pilot_native's pass, its call site sits on the same near page): what is in flight
//! posts now, in request order; the post site and every QueueJob site back to X4's (C's areaj_restore).
use super::c_api;
use super::posts_apply;
use super::probe_scans;
use super::state::STATE;
use super::types::{JOIN_MS, SITES};
use crate::perf::probe_helpers;

/// Deferral off, the jobs in flight released, every site of ours back to X4's call (C's areaj_restore).
pub fn sites_restore() {
    STATE.defer_on.set(0);
    probe_helpers::remove();
    if posts_apply::in_flight() != 0 {
        let _ = posts_apply::posts_apply(u64::MAX, JOIN_MS);
    }
    let _ = probe_scans::post_set(false);
    c_api::post_uninstall();
    for i in 0..SITES {
        if c_api::site_installed(i) && c_api::site_uninstall(i) {
            c_api::site_installed_set(i, false);
        }
    }
}
