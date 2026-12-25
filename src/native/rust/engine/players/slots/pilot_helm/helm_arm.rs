//! Arming (gate.pilot_helm, after gate.pilot_foot_slots, before the first tick, on the UI thread).
use x4::{CText, Ordering};

use super::c_api;
use super::pins_verify::pins;
use super::state::STATE;
use super::types::{DIGEST_DOMAIN, DUES, Due, Signal};

/// Arms with the functions in place: true armed, else false with the refusal's reason set (phelm_arm_using;
/// pstk_arm_refuse answers 0). C tests call it with fakes.
pub fn arm_using() -> bool {
    if c_api::armed() != 0 {
        return true;
    }
    if c_api::foot_armed() == 0 {
        return refuse(CText::of(c"helm_without_foot_slots"));
    }
    if !STATE.functions.get().complete() {
        return refuse(CText::of(c"helm_functions"));
    }
    slots_clear();
    STATE.told.store(0, Ordering::SeqCst);
    STATE.apart.store(0, Ordering::SeqCst);
    STATE.digest.set(DIGEST_DOMAIN);
    STATE.hold.set(false);
    c_api::set_board(0);
    c_api::set_failed(0);
    STATE.stage.set(CText::of(c"live"));
    STATE.why.set(CText::of(c"-"));
    c_api::set_armed(1);
    true
}

/// Refuses the arming: the reason into the arming row's text; false.
fn refuse(why: CText) -> bool {
    c_api::arm_refuse(why);
    false
}

/// Every slot's counters and dues to zero, field by field in C's order (memset(phelms, 0, sizeof phelms)).
fn slots_clear() {
    let empty = Due { npc: x4::Address::NULL, id: 0, kind: Signal(0), pad: 0 };
    for helm in &STATE.slots {
        for counter in [&helm.left, &helm.returned, &helm.waited, &helm.refused, &helm.kept, &helm.held] {
            counter.store(0, Ordering::Relaxed);
        }
        helm.due.set([empty; DUES]);
        helm.dues.set(0);
    }
}

/// Arms before the first tick, on the UI thread: the pins checked and X4's functions taken from the image; true
/// armed (phelm_arm).
pub fn arm() -> bool {
    if c_api::armed() == 0 {
        if c_api::issued() != 0 {
            return refuse(CText::of(c"helm_after_first_tick"));
        }
        if x4::os::thread_id() != c_api::ui_thread() {
            return refuse(CText::of(c"thread"));
        }
        if !pins() {
            c_api::arm_why_pins(c_api::pin_failed_rva());
            return false;
        }
        STATE.functions.set(c_api::Functions::from_image());
    }
    arm_using()
}
