//! Arming before the first tick (the four dispatch slots, the owner's screen, the cancel), the per-tick check that
//! the slots are still ours, the stop, and the ends' arming.
use x4::os;

use super::state::{STATE, clear, set_why};
use super::types::GRACE;
use super::{c_api, screen_install, slots_install, starts_queue};

/// X4's bytes back at the stop: the cancel, the screen, the stand hook, the four slots (cvo_restore).
pub fn restore() {
    c_api::end_restore();
    c_api::mode_restore();
    c_api::cancel_restore();
    c_api::stand_restore();
    starts_queue::restore(c_api::image_base());
    screen_install::restore();
    slots_install::restore_at(c_api::image_base());
    STATE.armed.set(0);
}

/// gate.conversation_owner(1), before the first tick: refusals in C's order, the counters reset only after a
/// successful install, the cancel armed last (cvo_arm).
pub fn arm() -> bool {
    if STATE.armed.get() != 0 {
        return true;
    }
    // Before the first tick, as every module the probe arms.
    if c_api::issued() != 0 {
        set_why(c"late");
        return false;
    }
    if !c_api::missions_armed() {
        set_why(c"needs_missions_per_player");
        return false;
    }
    if !c_api::conversation_family() {
        set_why(c"needs_conversation_family");
        return false;
    }
    if !c_api::pins_hold() {
        set_why(c"pins");
        return false;
    }
    if !c_api::screen_pins_hold() {
        set_why(c"screen_pins");
        return false;
    }
    if !slots_install::install_at(c_api::image_base()) {
        set_why(c"install");
        return false;
    }
    if !screen_install::install() {
        slots_install::restore_at(c_api::image_base());
        set_why(c"screen_install");
        return false;
    }
    STATE.state_reader.set(c_api::manager_state_reader());
    STATE.owner.set(0);
    STATE.owner_tick.set(0);
    STATE.owner_left_idle.set(0);
    STATE.owner_grace.set(GRACE);
    super::owner_take::clicks_reset();
    clear(&STATE.again);
    clear(&STATE.md_taken);
    starts_queue::arm();
    for counter in [
        &STATE.refused,
        &STATE.leave_failed,
        &STATE.unscoped,
        &STATE.inside,
        &STATE.scoped,
        &STATE.dispatches,
        &STATE.expired,
        &STATE.released,
        &STATE.busy,
        &STATE.taken,
    ] {
        clear(counter);
    }
    for counter in [&STATE.menus_hidden, &STATE.menus_shown, &STATE.dialogs_hidden, &STATE.dialogs_shown] {
        clear(counter);
    }
    // A menu opened on one client cancels nobody else's conversation.
    c_api::cancel_install();
    let _ = c_api::stand_install_c();
    c_api::mode_reset();
    if c_api::mode_install() == 0 {
        c_api::mode_restore();
    }
    c_api::end_reset();
    if c_api::end_install() == 0 {
        c_api::end_restore();
    }
    set_why(c"-");
    STATE.armed.set(1);
    true
}

/// 1 while the four dispatch slots, the screen and the cancel are ours; else why = slot_changed (cvo_check).
pub fn check() -> bool {
    if STATE.armed.get() == 0 {
        return true;
    }
    if STATE.installed.get() != 0
        && slots_install::intact_at(c_api::image_base())
        && screen_install::intact()
        && c_api::cancel_intact()
        && c_api::stand_intact_c() != 0
        && starts_queue::intact(c_api::image_base())
        && c_api::mode_intact() != 0
        && c_api::end_intact() != 0
    {
        return true;
    }
    set_why(c"slot_changed");
    false
}

/// gate.conversation_ends(1): after gate.conversation_owner(1), before the first tick, on the UI thread
/// (cvo_ends_arm). Later: yes when it is on, and what it has noted stays (scripts that start again).
pub fn ends_arm() -> bool {
    if STATE.armed.get() == 0 || os::thread_id() != c_api::ui_thread() {
        return false;
    }
    if c_api::issued() != 0 {
        return STATE.ends_on.get() != 0;
    }
    STATE.ended.set(0);
    clear(&STATE.ended_dispatches);
    STATE.ends_on.set(1);
    true
}
