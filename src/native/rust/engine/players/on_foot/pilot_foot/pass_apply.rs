//! Every live pass to the stop: the swap installed and intact, the UI guard holding GetUp, then K1.
use x4::CText;

use super::entries_install::{install, intact};
use super::reconcile_apply::reconcile;
use super::sensitivities_read::hold_fp_sensitivities;
use super::state::STATE;
use super::{c_api, fail};

/// The pass: true to go on, false failed (pfoot_pass).
pub fn pass() -> bool {
    if !STATE.armed.is_set() {
        return true;
    }
    if STATE.failed.is_set() {
        return false;
    }
    if c_api::guard_armed() == 0 || c_api::claim_ready() == 0 {
        return fail(c"foot_needs_guard");
    }
    if !STATE.installed.is_set() {
        if !install() {
            return fail(c"foot_install");
        }
        STATE.stage.set(CText::of(c"live"));
    } else if !intact() {
        return fail(c"foot_hook_lost");
    }
    hold_fp_sensitivities();
    reconcile(); // a client of slot 2..N: its own contexts (K1)
    true
}
