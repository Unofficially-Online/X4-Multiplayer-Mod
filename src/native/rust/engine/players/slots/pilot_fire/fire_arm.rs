//! Arming (UI thread, before the first admitted tick) and the gate tick's check.
use core::sync::atomic::Ordering;

use x4::{CText, os};

use super::c_api;
use super::receipt_write;
use super::state::STATE;
use super::types::mode;

/// Arms mode::RECORD or SCRIPT (UI thread, before the first tick, pilots armed, identities, pins, pilot_attack);
/// armed already: whether it is the same mode and the session runs (pfire_arm).
pub fn arm(wanted: i32) -> bool {
    if c_api::armed() != 0 {
        return wanted == STATE.mode.get() && c_api::session_active();
    }
    if (wanted != mode::RECORD && wanted != mode::SCRIPT)
        || !c_api::pilots_armed()
        || !c_api::session_active()
        || c_api::issued() != 0
        || os::thread_id() != c_api::ui_thread()
        || !c_api::world_identity_installed()
        || !c_api::pins()
    {
        STATE.stage.set(CText::of(c"refused"));
        return false;
    }
    if !c_api::attack_arm() {
        STATE.stage.set(CText::of(c"attacks"));
        return false;
    }
    for f in &STATE.slots {
        f.clear();
    }
    for m in &STATE.missiles {
        m.clear();
    }
    for counts in &STATE.second {
        counts.clear();
    }
    receipt_write::clear_seen();
    STATE.mode.set(wanted);
    c_api::set_armed(1);
    STATE.released.set(0);
    STATE.stage.set(CText::of(c"armed"));
    true
}

/// The gate tick's check: not armed, or no receipt failed (pfire_check; C's InterlockedCompareExchange64 read).
pub fn check() -> bool {
    c_api::armed() == 0 || STATE.failures.load(Ordering::SeqCst) == 0
}
