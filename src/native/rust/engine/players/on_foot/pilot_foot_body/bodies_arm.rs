//! Arming (gate.pilot_foot_bodies: after gate.pilot_foot and the stock slots, before the first tick, UI thread).
use x4::data::{component, connection_filter};
use x4::{Address, CText, Ordering};

use super::c_api;
use super::patches_install::moves_install;
use super::pins_verify::pins;
use super::state::STATE;

/// Refuses the arming: the reason into the arming row's text; pstk_arm_refuse's answer (0).
fn refuse(why: &'static core::ffi::CStr) -> bool {
    c_api::arm_refuse(CText::of(why)) != 0
}

/// Arms with X4's functions in place: true armed, else false with the reason set (pfbody_arm_using; C tests
/// call it with fakes). An identical rerun answers true.
pub fn arm_using() -> bool {
    if STATE.armed.is_set() {
        return true;
    }
    if c_api::foot_armed() == 0 {
        return refuse(c"bodies_without_foot");
    }
    if c_api::slot_armed() == 0 || c_api::slot_mask() & !1u32 == 0 {
        return refuse(c"bodies_without_slots");
    }
    if STATE.connect.get().is_none() || STATE.filter.get().is_null() {
        return refuse(c"bodies_functions");
    }
    counters_clear();
    moves_install(true);
    STATE.stage.set(CText::of(c"armed"));
    STATE.why.set(CText::of(c"-"));
    STATE.armed.set(true);
    true
}

/// The arming's resets in C's order; a chained C assignment (`a = b = 0`) stores right to left.
fn counters_clear() {
    STATE.failed.set(false);
    STATE.mask.set(0);
    STATE.parked.set(false);
    STATE.seated_since.set(0);
    STATE.back.fill(0);
    STATE.roomless.store(0, Ordering::Relaxed);
    STATE.returns.store(0, Ordering::Relaxed);
    STATE.kill_installed.set(false);
    STATE.kill_late.store(0, Ordering::Relaxed);
    STATE.kill_spared.store(0, Ordering::Relaxed);
    STATE.kill_off.store(0, Ordering::Relaxed);
    STATE.camera_install_fails.store(0, Ordering::Relaxed);
    STATE.camera_caller.store(0, Ordering::Relaxed);
    STATE.camera_reverted.store(0, Ordering::Relaxed);
    STATE.camera_guarded.store(0, Ordering::Relaxed);
    STATE.held.store(0, Ordering::Relaxed);
    STATE.no_camera.fill(0);
    STATE.moves_plain.store(0, Ordering::Relaxed);
    STATE.moves_parked.store(0, Ordering::Relaxed);
    STATE.moves_scoped.store(0, Ordering::Relaxed);
    STATE.rooms_passed.store(0, Ordering::Relaxed);
    STATE.rooms_held.store(0, Ordering::Relaxed);
    STATE.drive_skips.store(0, Ordering::Relaxed);
    STATE.drives.store(0, Ordering::Relaxed);
    STATE.room_notices.store(0, Ordering::Relaxed);
    STATE.rooms_home.store(0, Ordering::Relaxed);
    STATE.rooms_sat.store(0, Ordering::Relaxed);
    STATE.rooms_moved.store(0, Ordering::Relaxed);
    c_api::ground_reset();
}

/// Arms before the first tick on the UI thread: pins, the running filter object, X4's functions from the image;
/// true armed (pfbody_arm).
pub fn arm() -> bool {
    if !STATE.armed.is_set() {
        if c_api::issued() != 0 {
            return refuse(c"bodies_after_first_tick");
        }
        if x4::os::thread_id() != c_api::ui_thread() {
            return refuse(c"thread");
        }
        if !pins() {
            c_api::arm_why_pins(c_api::pin_failed_rva());
            return false;
        }
        // The running process's filter object: its vtable is the player slot filter's, relocated.
        let base = c_api::image_base();
        let filter = x4::image::address_in(base, connection_filter::global::PLAYER_SLOT.rva);
        let vtable = x4::image::address_in(base, connection_filter::global::PLAYER_SLOT_VTABLE.rva);
        if base.is_null() || filter.read::<usize>().map(Address::new) != Some(vtable) {
            return refuse(c"bodies_filter");
        }
        STATE.connect.set(x4::image::address(component::proposed::function::CONNECT_BY_FILTER.rva).as_c_fn());
        STATE.filter.set(x4::image::address_in(base, connection_filter::global::PLAYER_SLOT.rva));
        STATE.mark.set(x4::image::address(component::proposed::function::SET_IN_UNIVERSE.rva).as_c_fn());
        c_api::set_unplace();
        // Its entry may be the attention module's hook: called as it stands.
        STATE.attention.set(x4::image::address(component::function::SET_ATTENTION.rva).as_c_fn());
    }
    arm_using()
}
