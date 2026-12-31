//! The arming (ul_arm), before the snapshot load and the first admitted frame, on the MoveWorker: the lazy
//! updates' pins, the Lua runtime's range, the ring and our page, the code on it, the counters, then each
//! target's jump.
use x4::os;

use super::c_api;
use super::callers_count::clear_callers;
use super::hooks_install::{install_target, write_code};
use super::hooks_restore::restore;
use super::state::{STATE, set_stage};
use super::types::{MODE_BLOCK, MODE_KEY, MODE_OBSERVE, MODE_OFF, TARGETS};

/// Arms `mode`; an armed module answers whether it runs in that mode.
pub fn arm(mode: i32) -> bool {
    if STATE.installed.get() != 0 {
        return c_api::active() != 0 && STATE.mode.get() == mode;
    }
    if mode != MODE_OBSERVE && mode != MODE_BLOCK && mode != MODE_KEY {
        set_stage(c"mode");
        return false;
    }
    if c_api::active() == 0
        || c_api::boot_mode() == 0
        || c_api::boot_phase() != 0
        || c_api::issued() != 0
        || os::thread_id() != c_api::ui_thread()
    {
        return false;
    }
    if c_api::identities_installed() == 0 {
        set_stage(c"needs");
        return false;
    }
    for i in 0..TARGETS as u32 {
        if c_api::target_state(i) != 0 {
            set_stage(c"pins");
            return false;
        }
    }
    if STATE.from_lua_fn.get().is_none() && !c_api::find_lua_module() {
        set_stage(c"lua");
        return false;
    }
    c_api::alloc_ring();
    if STATE.page.get().is_null() {
        STATE.page.set(c_api::alloc_page());
    }
    if !c_api::ring_present() || STATE.page.get().is_null() {
        set_stage(c"page");
        return false;
    }
    if !write_code() {
        set_stage(c"page");
        return false;
    }
    clear_counters();
    STATE.mode.set(mode);
    STATE.installed.set(1);
    for i in 0..TARGETS as u32 {
        if !install_target(i) {
            set_stage(c"cas");
            restore();
            STATE.installed.set(0);
            STATE.mode.set(MODE_OFF);
            return false;
        }
        STATE.done.set(STATE.done.get() | (1 << i));
    }
    set_stage(c"armed");
    true
}

/// The arming's counter resets, in C's order.
fn clear_counters() {
    STATE.lua.fill(0);
    STATE.sim.fill(0);
    clear_callers();
    for counter in &STATE.other {
        counter.store(0, x4::Ordering::Relaxed);
    }
    STATE.blocked.set(0);
    STATE.unmapped.set(0);
    STATE.unkeyed.set(0);
    STATE.keyed.fill(0);
    c_api::clear_rows();
    STATE.failures.store(0, x4::Ordering::Relaxed);
    STATE.restored.set(0);
    STATE.map_blocked.set(0);
    STATE.map_passed.set(0);
    c_api::clear_needs();
    c_api::clear_notes();
    c_api::clear_money();
    c_api::clear_reserved();
    STATE.display_blocked.set(0);
    STATE.early.set(0);
    STATE.display_passed.set(0);
    STATE.display_target.fill(0);
}
