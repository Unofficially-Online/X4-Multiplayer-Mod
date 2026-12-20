//! The stop (X4's bytes back by compare-and-swap at each site still ours) and the counters' reset at arming.
use core::ffi::c_int;
use core::sync::atomic::Ordering;

use x4::CText;

use super::c_api;
use super::state::STATE;

/// The stop: X4's bytes back where the sites are still ours (take, sound, music: C's order); the hook off
/// (C: laud_restore).
pub fn restore() {
    let _ = super::super::p2_sensory::restore();
    if STATE.installed.get() != 0 {
        let mut clean: c_int = c_api::alert_restore();
        if c_api::take_site_ours() {
            clean &= c_api::take_site_restore();
        }
        if c_api::sound_site_ours() {
            clean &= c_api::sound_site_restore();
        }
        if c_api::music_site_ours() {
            clean &= c_api::music_site_restore();
        }
        if clean != 0 {
            STATE.installed.set(0);
        } else {
            STATE.why.set(CText::of(c"restore"));
        }
    }
    STATE.on.set(0);
}

/// The counters, the last space music and the walk's fault back to zero (C: laud_reset).
pub fn reset() {
    for counter in [
        &STATE.calls,
        &STATE.own,
        &STATE.dropped,
        &STATE.other,
        &STATE.spaces,
        &STATE.walk_faults,
        &STATE.collect_p1,
        &STATE.collect_dropped,
        &STATE.collect_own,
        &STATE.alert_own,
        &STATE.alert_dropped,
        &STATE.alert_other,
        &STATE.alert_runs,
        &STATE.alert_x4,
    ] {
        counter.store(0, Ordering::SeqCst);
    }
    c_api::alert_reset();
    super::super::p2_sensory::reset();
    STATE.last.set(0);
    STATE.walk_off.set(0);
}
