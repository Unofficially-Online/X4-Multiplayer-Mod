//! gate.join_pctl(1): the admission pass hooked before the first step (C's jpctl_arm).
use super::c_api::{issued_tick, set_admit_extra, set_admit_passes};
use super::state::STATE;

/// Arms the joiner's write: jadmit_extra = jpctl_admit, join_admit_passes = jadmit_dispatch (in C's order); false
/// once the session has stepped, unless it is armed already (scripts that start again).
pub fn arm() -> bool {
    if issued_tick() != 0 {
        return STATE.armed.is_set();
    }
    STATE.armed.set(true);
    set_admit_extra();
    set_admit_passes();
    true
}
