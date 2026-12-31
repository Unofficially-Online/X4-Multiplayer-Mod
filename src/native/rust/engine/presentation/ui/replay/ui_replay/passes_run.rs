//! The module's part of every pass and the stop (C's ui_replay/install.h, second half): the install at the first
//! pass after the prerequisites, the check of the jumps at every later one, the take-back past the window, the
//! families riding on the replay's pass (trade, faction, guard) and the restore of every family at the stop.
use x4::CText;

use super::c_api;
use super::hooks_install::{install, intact, uninstall};
use super::replays_arm::fail;
use super::state::STATE;
use super::types::family;

/// The trade, faction and UI guard parts of the pass, each failing the replay with its own reason (C's
/// uirep_guard_pass).
pub fn guard_pass(tick: u64) -> bool {
    (c_api::trade_pass(tick) || fail(c_api::trade_why()))
        && (c_api::faction_pass(tick) || fail(c_api::faction_why()))
        && (c_api::guard_pass(tick) || fail(c_api::guard_why()))
}

/// Lua found a problem (a refused section, a reference): the replay stops, and the next pass with it, on the frame
/// thread (C's uirep_async_fail).
pub fn async_fail(why: CText) {
    fail(why);
    c_api::native_async_fail(why);
}

/// The module's part of a pass (pnat_pass, every tick, frame thread, before the stock records; C's uirep_pass).
pub fn pass(tick: u64) -> bool {
    if c_api::failed() {
        return fail(STATE.why.get());
    }
    // before the install below: the guard stood in for these hooks in the wait
    if !c_api::guard_end_wait() {
        return fail(CText::of(c"ui_guard_wait"));
    }
    if tick > c_api::pilot_stop() {
        STATE.stopped.set(1);
        c_api::plot_restore();
        if !super::ui_half::restore() {
            return fail(CText::of(c"ui_half_restore"));
        }
        if STATE.installed.get() != 0 {
            uninstall();
            if STATE.restored.get() == 0 {
                return fail(CText::of(c"ui_restore"));
            }
            STATE.stage_name.set(CText::of(c"stopped"));
        }
        return guard_pass(tick);
    }
    if !super::ui_half::intact() {
        return fail(CText::of(c"ui_half_lost"));
    }
    if STATE.installed.get() == 0 {
        if !c_api::runtime_ids_set() {
            return fail(CText::of(c"ui_runtime_ids")); // set right before the load, after the arming
        }
        if c_api::families() & family::MISSILES != 0 && !c_api::fire_armed() {
            return fail(CText::of(c"ui_missiles_need_fire")); // the launchers: pilot fire
        }
        if !c_api::missions_ready() {
            return fail(c_api::missions_why()); // missions, conversation: the guard with their groups
        }
        if !c_api::faction_ready() {
            return fail(c_api::faction_why()); // faction: armed, with the guard
        }
        if !install() {
            return fail(CText::of(c"ui_install"));
        }
        STATE.stage_name.set(CText::of(c"live"));
        return guard_pass(tick);
    }
    if !intact() || c_api::plot_intact() == 0 {
        return fail(CText::of(c"ui_hook_lost"));
    }
    if tick > 0 {
        super::ui_thread::pass(tick);
    }
    guard_pass(tick)
}

/// The stop: every family's restore in C's order, then the jumps taken back; "restore_refused" when they stay
/// (C's uirep_restore).
pub fn restore() {
    if !super::ui_half::restore() {
        fail(CText::of(c"ui_half_restore"));
    }
    super::step_driver::reset();
    if !c_api::armed() {
        return;
    }
    STATE.stopped.set(1);
    c_api::research_restore();
    c_api::mission_owners_restore();
    c_api::conversation_restore();
    c_api::plot_restore();
    c_api::guard_restore();
    c_api::trade_restore();
    c_api::settings_restore();
    if STATE.installed.get() != 0 {
        uninstall();
    }
    if STATE.installed.get() != 0 {
        STATE.stage_name.set(CText::of(c"restore_refused"));
    }
}
