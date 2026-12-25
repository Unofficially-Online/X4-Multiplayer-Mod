//! gate.md_media(1): before the first tick. The call and the vtable slot change later, in the probe's frame once
//! the slots' near page is there (frame_apply); until then X4's own way.
use core::sync::atomic::Ordering::SeqCst;

use x4::{Address, CText, gate};

use super::c_api;
use super::pins_verify;
use super::state::STATE;

/// Arms the module: true armed (C: mdv_arm).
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
    let pins_hold = match STATE.pin.get() {
        Some(test_pin) => test_pin() != 0,
        None => pins_verify::pins(),
    };
    if !pins_hold {
        STATE.why.set(CText::of(c"pins"));
        return false;
    }
    STATE.base.set(image);
    c_api::functions_fill();
    STATE.conv_pinned.set(i32::from(c_api::conversation_move_pinned()));
    STATE.conv_adds.store(0, SeqCst);
    for picture in &STATE.pictures {
        picture.clear();
    }
    STATE.made.set(Address::NULL);
    STATE.install_tried.set(0);
    STATE.seq.set(0);
    STATE.answers.store(0, SeqCst);
    STATE.answers_gone.store(0, SeqCst);
    STATE.answers_scoped.store(0, SeqCst);
    STATE.answers_refused.store(0, SeqCst);
    STATE.answers_foreign.store(0, SeqCst);
    for counter in [
        &STATE.actions,
        &STATE.started,
        &STATE.replaced,
        &STATE.same_key,
        &STATE.same_key_menu,
        &STATE.failed,
        &STATE.interactive,
        &STATE.full,
        &STATE.timeouts,
        &STATE.gone,
        &STATE.ui_starts,
        &STATE.ui_none,
        &STATE.ui_stops,
        &STATE.ui_releases,
        &STATE.ui_hidden,
        &STATE.ui_shown,
        &STATE.hidden_starts,
        &STATE.refills,
        &STATE.present_scope,
        &STATE.present_world,
        &STATE.present_cmd,
        &STATE.present_ai,
    ] {
        counter.store(0, SeqCst);
    }
    STATE.armed.set(1);
    STATE.why.set(CText::of(c"-"));
    true
}
