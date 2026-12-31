//! UniverseFrameUpdate's step of B, then of the new scenes C, D (E..), carried out in X4 (C's vsc_step).
use core::sync::atomic::Ordering;

use x4::Address;

use super::c_api::{self, EXTRA_SCENES, TABLE_SCENES};
use super::state::STATE;
use crate::perf::sector_owner::rides;

/// X4's step of `scene` (B), then each new scene with the same time (C's vsc_step, called through the stub).
pub fn steps_apply(scene: Address, time: f64) {
    c_api::step_call_count();
    c_api::scene_step(scene, time);
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return;
    }
    for i in
        (0..EXTRA_SCENES).filter(|&i| i < TABLE_SCENES || !rides::is_idle(i - TABLE_SCENES)).map(|i| i as u32)
    {
        // C reads the volatile entry twice: for the check and for the call.
        if !c_api::extra_scene(i).is_null() {
            c_api::scene_step(c_api::extra_scene(i), time);
            STATE.steps.bump();
        }
    }
}
