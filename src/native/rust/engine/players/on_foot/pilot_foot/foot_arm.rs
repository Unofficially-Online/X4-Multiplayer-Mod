//! Arming: after gate.pilot_stock, before the first tick, on the UI thread: the pins, X4's functions from the
//! image (the K1 helpers only where pinned), the docked menu's GetUp claimed, the state reset.
use x4::CText;
use x4::data::{first_person_controller, input, message_manager, player, player_controller, timer_base};
use x4::facts::Function;

use super::pins_verify::pins;
use super::state::STATE;
use super::types::FootState;
use super::{at, base, c_api, look_swap};

/// An X4 function of the image when its pin holds (C's `hash_ok(...) ? X4P(rva) : NULL`).
fn pinned(function: &Function) -> bool {
    c_api::pin_holds(function)
}

/// X4's functions and sites from the image; the K1 helpers only where pinned (pfoot_use_image).
fn use_image() {
    use first_person_controller::proposed::function as fpc;
    STATE.context_original.set(Some(fpc::INPUT_CONTEXT_CHANGED.as_c_fn()));
    c_api::set_handlers_from_image();
    STATE.fp_refresh.set(Some(fpc::REFRESH_INPUT_CONTEXTS.as_c_fn()));
    let ui_on = &player::proposed::function::FIRST_PERSON_UI_ON;
    let ui_off = &player::proposed::function::FIRST_PERSON_UI_OFF;
    if pinned(ui_on) && pinned(ui_off) {
        STATE.fp_ui.set([Some(ui_off.as_c_fn()), Some(ui_on.as_c_fn())]);
    } else {
        STATE.fp_ui.set([None, None]);
    }
    let request = &player::proposed::function::REQUEST_GET_UP_CONTEXT;
    let withdraw = &input::proposed::function::WITHDRAW_CONTEXT;
    if pinned(request) && pinned(withdraw) {
        STATE.getup_request.set(Some(request.as_c_fn()));
        STATE.context_withdraw.set(Some(withdraw.as_c_fn()));
    } else {
        STATE.getup_request.set(None);
        STATE.context_withdraw.set(None);
    }
    let set_player = &message_manager::proposed::function::UI_MESSAGE_MANAGER_SET_PLAYER;
    STATE.ui_set_player.set(if pinned(set_player) { Some(set_player.as_c_fn()) } else { None });
    let undock = &player::proposed::function::UPDATE_UNDOCK_CONTEXT;
    STATE.undock_set.set(if pinned(undock) { Some(undock.as_c_fn()) } else { None });
    look_swap::set_site_from_image();
    c_api::set_time_lock(x4::image::address(timer_base::global::LOCK.rva));
}

/// The state a fresh arming starts from (pfoot_reset_state).
pub fn reset_state() {
    STATE.k1_held.set(0);
    STATE.lua_menus.set(-1);
    STATE.lua_menus_tick.set(0);
    STATE.stale_run.set(0);
    STATE.stale_on.set(false);
    STATE.stale_left.set(0);
    STATE.seat_kind.set(0);
    STATE.seat_in.set(false);
    STATE.unstuck_due.set(false);
    STATE.load_enabled.set(
        !base().is_null()
            && at(player_controller::global::INPUT_CONTROLS_STARTED.rva)
                .read::<u8>()
                .is_some_and(|enabled| enabled != 0),
    );
    c_api::stale_reset();
    STATE.failed.set(false);
    STATE.on.set(false);
    STATE.local_fp.set(-1);
    STATE.state.set(FootState::SEATED);
    STATE.script_seat.set(false);
    STATE.transition_tick.set(0);
    STATE.leave_tick.set(0);
    STATE.stage.set(CText::of(c"armed"));
    STATE.why.set(CText::of(c"-"));
    STATE.frame_hash.set(0);
    STATE.frame_flag.set(0);
}

/// Armed after gate.pilot_stock, before the first tick; an identical rerun answers true (pfoot_arm_using).
pub fn arm_using() -> bool {
    if STATE.armed.is_set() {
        return true;
    }
    if c_api::native_stock() == 0 {
        return c_api::arm_refuse(CText::of(c"foot_without_stock")) != 0;
    }
    if STATE.context_original.get().is_none() || c_api::handler(c_api::STATE_HANDLER).is_null() {
        return c_api::arm_refuse(CText::of(c"foot_functions")) != 0;
    }
    if c_api::claim() == 0 {
        return false; // the docked menu's GetUp: this module's guard entry
    }
    reset_state();
    STATE.armed.set(true);
    true
}

/// gate.pilot_foot's arming: refused after the first tick or off the UI thread; the pins first (pfoot_arm).
pub fn arm() -> bool {
    if !STATE.armed.is_set() {
        if c_api::issued() != 0 {
            return c_api::arm_refuse(CText::of(c"foot_after_first_tick")) != 0;
        }
        if x4::os::thread_id() != c_api::ui_thread() {
            return c_api::arm_refuse(CText::of(c"thread")) != 0;
        }
        if !pins() {
            c_api::arm_why_pins(c_api::pin_failed_rva());
            return false;
        }
        if STATE.context_original.get().is_none() {
            use_image();
        }
    }
    arm_using()
}
