//! Arming: the 17 actions' vtable slots to our wrappers (every vtable must hold build 9.00's stock execute, else
//! nothing is armed), and the menu state's site.
use core::sync::atomic::Ordering;

use x4::{CText, gate};

use super::c_api;
use super::hook_restore::uninstall;
use super::state::STATE;
use super::types::ACTIONS;

/// gate.md_presentation(1): before the first tick, on the frame thread, so no action is inside a slot now (C:
/// mdp_arm).
pub fn arm() -> bool {
    if STATE.armed.get() != 0 {
        return true;
    }
    if !c_api::image_found() || !gate::active() {
        STATE.why.set(CText::of(c"not_started")); // the gate's start finds the image
        return false;
    }
    if gate::tick() != 0 || !gate::on_frame_thread() {
        STATE.why.set(CText::of(c"late_or_thread"));
        return false;
    }
    for i in 0..ACTIONS {
        if !c_api::action_stock(i) {
            STATE.why.set(c_api::action_name(i));
            return false;
        }
    }
    for i in 0..ACTIONS {
        STATE.original.set_at(i, c_api::action_execute(i));
        if !c_api::slot_install(i) {
            uninstall();
            STATE.why.set(CText::of(c"swap"));
            return false;
        }
        STATE.installed.set_at(i, 1);
    }
    STATE.runs.store(0, Ordering::SeqCst);
    for skips in &STATE.skips {
        skips.store(0, Ordering::SeqCst);
    }
    STATE.armed.set(1);
    STATE.why.set(CText::of(c"-"));
    STATE.menu_kept.store(0, Ordering::SeqCst);
    STATE.menu_cancelled.store(0, Ordering::SeqCst);
    STATE.menu_talk_held.store(0, Ordering::SeqCst);
    STATE.help_held.store(0, Ordering::SeqCst);
    STATE.notify_held.store(0, Ordering::SeqCst);
    STATE.marks_on.set(false);
    STATE.marked.store(0, Ordering::SeqCst);
    super::notify_filter::reset_money_transfers();
    c_api::signal_install();
    STATE.menu_on.set(i32::from(c_api::menu_pins_hold()));
    true
}

/// gate.md_menu_state(1): after the gate's start, before the first tick, on the frame thread (C: mdm_arm).
pub fn menu_state_arm() -> bool {
    if STATE.menu_state_armed.get() != 0 {
        return true;
    }
    if !c_api::image_found() || !gate::active() {
        STATE.menu_state_why.set(CText::of(c"not_started"));
        return false;
    }
    if gate::tick() != 0 || !gate::on_frame_thread() {
        STATE.menu_state_why.set(CText::of(c"late_or_thread"));
        return false;
    }
    if !c_api::menu_state_pinned() {
        STATE.menu_state_why.set(CText::of(c"pin"));
        return false;
    }
    if !c_api::menu_state_write() {
        STATE.menu_state_why.set(CText::of(c"site"));
        return false;
    }
    STATE.menu_state_armed.set(1);
    STATE.menu_state_why.set(CText::of(c"-"));
    true
}
