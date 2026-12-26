//! gate.md_fullscreen(1): before the first tick, after gate.md_media(1). The sites change later, in the probe's
//! frame once the slots' near page is there (scenes_count); until then X4's own way.
use core::sync::atomic::Ordering::SeqCst;

use x4::{Address, CText, gate};

use super::c_api::{self, Functions};
use super::pins_verify;
use super::state::STATE;

/// Arms the module: true armed (C: mfs_arm).
pub fn arm() -> bool {
    if STATE.armed.get() != 0 {
        return gate::active(); // an identical re-arm after a loading-UI reload
    }
    let image = c_api::image();
    if image.is_null() || !gate::active() {
        STATE.why.set(CText::of(c"not_started"));
        return false;
    }
    if gate::tick() != 0 || !gate::on_frame_thread() {
        STATE.why.set(CText::of(c"late_or_thread"));
        return false;
    }
    if !c_api::md_media_armed() {
        STATE.why.set(CText::of(c"md_media"));
        return false;
    }
    let pins_hold = match STATE.pin.get() {
        Some(test_pin) => test_pin() != 0,
        None => pins_verify::pins(),
    };
    if !pins_hold {
        STATE.why.set(CText::of(c"pins"));
        return false;
    }
    STATE.base.set(image);
    STATE.functions.set(Functions::from_image());
    for counter in [
        &STATE.key_recorded,
        &STATE.key_applied,
        &STATE.key_foreign,
        &STATE.key_unpresented,
        &STATE.key_unfocused,
        &STATE.key_dropped,
        &STATE.key_masked,
        &STATE.key_raises,
    ] {
        counter.store(0, SeqCst);
    }
    STATE.key_foreign_now.set(0);
    for e in &STATE.scenes {
        e.clear();
    }
    STATE.mark.clear();
    STATE.install_tried.set(0);
    STATE.end_held.set(0);
    STATE.end_rng.set(Address::NULL);
    for counter in [
        &STATE.seen,
        &STATE.owned,
        &STATE.hidden,
        &STATE.shown,
        &STATE.cameras,
        &STATE.passes,
        &STATE.skipped,
        &STATE.held,
        &STATE.listener_local,
        &STATE.rng_moved,
        &STATE.gone,
        &STATE.full,
        &STATE.camera_full,
        &STATE.camera_again,
    ] {
        counter.store(0, SeqCst);
    }
    STATE.armed.set(1);
    STATE.why.set(CText::of(c"-"));
    true
}
