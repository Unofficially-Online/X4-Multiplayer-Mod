//! Arming (gate.pilot_aim on the UI thread, after pilot_fire 'record'): X4's code checked, X4's functions at the
//! entries and those the rules ask taken from the image, the vtable entries in (paim_arm).
use x4::CText;
use x4::data::{basic_shoot_controller, component, lib, r#macro, shoot_controller, stub, weapon};
use x4::image;

use super::c_api;
use super::entries_install::{install, pins, uninstall};
use super::ship_place_resolve;
use super::state::STATE;
use super::types::{ENTRIES, GUNS, LockState, SLOTS};

/// Arm the aim (with the aim assist when `assist`): true armed; else false with the reason in why. Armed
/// already: true when the assist asked is the one armed.
pub fn arm(assist: bool) -> bool {
    if c_api::aim_armed() != 0 {
        return assist == (STATE.assist_on.get() != 0);
    }
    if x4::os::thread_id() != c_api::ui_thread() {
        STATE.why.set(CText::of(c"thread"));
        return false;
    }
    if !c_api::fire_records() {
        STATE.why.set(CText::of(c"fire_record"));
        return false;
    }
    if !pins() {
        STATE.why.set(CText::of(c"pins"));
        return false;
    }
    let not_manual = image::address(lib::proposed::rva::RETURN_FALSE_B38C0);
    let one = image::address(stub::proposed::rva::RETURN_ONE_FLOAT);
    STATE.manual_original.set(not_manual.as_c_fn());
    STATE.lock_original.set(not_manual.as_c_fn());
    STATE.target_original.set(image::address(shoot_controller::proposed::rva::NO_TARGET).as_c_fn());
    STATE
        .via_original
        .set(image::address(basic_shoot_controller::proposed::function::TARGET_VIA.rva).as_c_fn());
    STATE.player_original.set(not_manual.as_c_fn());
    STATE.reach_original.set(one.as_c_fn());
    STATE.distance_original.set(one.as_c_fn());
    STATE.dot_original.set(image::address(weapon::function::AIM_INDICATOR_WANTED.rva).as_c_fn());
    c_api::set_original_aim();
    c_api::set_functions(
        image::address(component::proposed::function::AIM_POINT_NEAREST.rva),
        image::address(r#macro::proposed::function::SHIP_DATA.rva),
        image::address(r#macro::function::GET_DESTRUCTIBLE_DEFAULTS.rva),
        image::address(component::function::GET_DISTANCE_SQ_TO.rva),
    );
    STATE.locks.set([[LockState::ZERO; GUNS]; SLOTS]);
    let mut last = STATE.track_last.get();
    last.tick = 0;
    STATE.track_last.set(last);
    for i in 0..ENTRIES {
        if !install(i) {
            uninstall();
            STATE.why.set(c_api::entry_why(i as u32));
            return false;
        }
    }
    ship_place_resolve::begin();
    STATE.assist_on.set(i32::from(assist));
    c_api::set_aim_armed(1);
    STATE.why.set(CText::of(c"armed"));
    true
}
