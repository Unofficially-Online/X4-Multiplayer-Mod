//! gate.spline_phase(1): the calculator at the frame's phase points only; repeatable, as the setup's repeat needs
//! (C: scw_phase_arm).
use x4::thread::event_create;
use x4::{CText, Ordering};

use super::c_api;
use super::hook_install::install;
use super::long_waits;
use super::site_verify::owned;
use super::state::STATE;

/// Arm the phase: its manual-reset event (once), the hook, the counts zeroed, the phase on; an armed phase answers
/// whether the hook is still ours.
pub fn arm_phase() -> bool {
    if c_api::phase_on() != 0 {
        return owned();
    }
    let p = &STATE.phase;
    if p.event.get().is_none() {
        p.event.set(event_create(true, false));
    }
    if p.event.get().is_none() {
        STATE.watch.stage.set(CText::of(c"phase_event"));
        return false;
    }
    if !install() {
        return false;
    }
    for count in [&p.max_us, &p.timeouts, &p.held, &p.jobs, &p.drains, &p.steer_held, &p.steer_calls] {
        count.store(0, Ordering::SeqCst);
    }
    long_waits::forget();
    c_api::set_phase_on(true);
    true
}
