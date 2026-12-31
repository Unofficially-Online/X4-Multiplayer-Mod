//! The arming: Lua, after gate.ui_replay, before the first admitted tick, on the UI thread. An identical rerun
//! after a reload answers true.
use x4::state::CText;
use x4::{Ordering, Row, os};

use super::c_api;
use super::kinds_compute::compute_kinds;
use super::pins_verify::verify_pins;
use super::state::STATE;
use super::types::{ALL_GROUPS, MAX};
use super::wait_resolve::reset_wait;

/// The arming refused for `why` (uiguard_refuse): always false.
pub fn refuse(why: CText) -> bool {
    STATE.arm_why.set(why);
    false
}

/// The arming with `groups` once the thread and the pins are known good (uiguard_arm_using; tests call it).
pub fn arm_using(groups: u32) -> bool {
    if c_api::guard_armed() != 0 {
        return if STATE.groups.get() == groups { true } else { refuse(CText::of(c"rerun")) };
    }
    if groups == 0 || groups & !ALL_GROUPS != 0 {
        return refuse(CText::of(c"groups"));
    }
    if c_api::replay_armed() == 0 {
        return refuse(CText::of(c"needs_ui_replay"));
    }
    STATE.groups.set(groups);
    STATE.installed.set(0);
    STATE.restored.set(1);
    STATE.live.set(0);
    STATE.stage.set(CText::of(c"armed"));
    STATE.why_text.set(CText::of(c"-"));
    STATE.arm_why.set(CText::of(c"-"));
    STATE.on.fill(0);
    for i in 0..MAX {
        STATE.counts.refused_by[i].store(0, Ordering::Relaxed);
    }
    compute_kinds();
    reset_wait();
    // C's chained assignment, right to left
    STATE.counts.allowed.store(0, Ordering::Relaxed);
    STATE.counts.ring_lost.store(0, Ordering::Relaxed);
    STATE.counts.refused.store(0, Ordering::Relaxed);
    STATE.counts.queries.store(0, Ordering::Relaxed);
    STATE.counts.passed.store(0, Ordering::Relaxed);
    STATE.ring_tail.set(0);
    STATE.ring_head.set(0);
    c_api::set_guard_armed();
    true
}

/// gate.ui_guard's arming (uiguard_arm): refused after the first tick, off the UI thread, or when a pin fails.
pub fn arm(groups: u32) -> bool {
    if c_api::guard_armed() != 0 {
        return arm_using(groups);
    }
    if c_api::issued() != 0 {
        return refuse(CText::of(c"after_first_tick"));
    }
    if os::thread_id() != c_api::ui_thread() {
        return refuse(CText::of(c"thread"));
    }
    if !verify_pins() {
        let failed = c_api::pin_failed();
        STATE.pin_why_text.with_mut(|text| {
            Row::begin(text).append_text("pins_ui_guard:").append_hex(failed);
        });
        return refuse(c_api::pin_why_text());
    }
    arm_using(groups)
}
