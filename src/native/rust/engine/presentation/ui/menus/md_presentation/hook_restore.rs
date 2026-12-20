//! The stop: every slot still holding our wrapper back to X4's execute; the menu state's site back.
use x4::CText;

use super::c_api;
use super::state::STATE;
use super::types::ACTIONS;

/// Every slot back that still holds our wrapper; true when none of ours is left (C: mdp_uninstall).
pub fn uninstall() -> bool {
    let mut clean = true;
    for i in 0..ACTIONS {
        if STATE.installed.at(i) != 0 {
            if c_api::slot_uninstall(i) {
                STATE.installed.set_at(i, 0);
            } else {
                clean = false;
            }
        }
    }
    clean
}

/// The session's end: the help rule off, the stock functions back in their slots (C: mdp_restore).
pub fn restore() {
    c_api::signal_uninstall();
    super::notify_filter::reset_money_transfers();
    STATE.help_on.set(0);
    if STATE.armed.get() == 0 {
        return;
    }
    if !uninstall() {
        STATE.why.set(CText::of(c"restore"));
    }
    STATE.armed.set(0);
}

/// The menu state's site back to X4's call (C: mdm_restore).
pub fn menu_state_restore() {
    if STATE.menu_state_armed.get() == 0 {
        return;
    }
    if !c_api::menu_state_unwrite() {
        STATE.menu_state_why.set(CText::of(c"restore"));
    }
    STATE.menu_state_armed.set(0);
}
