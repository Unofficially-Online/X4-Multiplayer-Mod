//! gate.join_passes_admit(1): the admission's hook set before the first step (C's jpass_arm).
use super::c_api::{issued_tick, set_admit_passes};
use super::state::STATE;

/// Arms the pass of T and sets join_admit_passes = jadmit_dispatch; false once it ran, or once the session
/// stepped unless it is armed already (scripts that start again).
pub fn arm() -> bool {
    if issued_tick() != 0 {
        return STATE.armed.is_set();
    }
    if STATE.done.is_set() {
        return false;
    }
    STATE.armed.set(true);
    set_admit_passes();
    true
}
