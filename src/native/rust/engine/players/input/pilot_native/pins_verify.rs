//! The pins of both modes: X4's functions the hooks patch, restate, skip or route, their callers, and stock
//! piloting's own (its posts, the response curve, the handlers a replayed id may reach, the aim, the view's code),
//! each checked once on the loaded image; the first that fails is named in pin_failed_rva.
use x4::c::is;
use x4::data::{
    camera, component, engine, game, input, input_config, input_mapping, missile_launcher,
    navigation_controller, options, player, player_controller, player_shoot_controller, ship, weapon,
};
use x4::facts::Function;
use x4::require::pin_ok;

use super::c_api::*;

/// 'native' mode's pins in C's order (pnat_pin_table): the patched entries, the restated and skipped bodies,
/// their callers and the routed vtable functions.
static NATIVE_PINS: [&Function; 34] = [
    &player_controller::proposed::pin::AGENT_HAS_AUTHORITY_WHOLE,
    &player_controller::proposed::pin::CURSOR_STEERING_PROLOGUE,
    &player_controller::proposed::pin::SPACE_CONTEXT_CALLBACK,
    &input_mapping::proposed::pin::DISPATCH_ACTION_WHOLE,
    &input_mapping::proposed::pin::DISPATCH_STATE_WHOLE,
    &input_mapping::proposed::pin::DISPATCH_RANGE_WHOLE,
    &input::proposed::pin::PROCESS_EVENTS_A_WHOLE,
    &input::proposed::pin::PROCESS_EVENTS_B_WHOLE,
    &input::proposed::pin::UPDATE_WHOLE,
    &player_controller::proposed::pin::STATE_HANDLER_WHOLE,
    &player_controller::proposed::pin::RANGE_HANDLER_WHOLE,
    &player_controller::proposed::pin::ACTION_HANDLER_WHOLE,
    &player_controller::proposed::pin::THROTTLE_STEP_WHOLE,
    &player_controller::proposed::pin::MATCH_SPEED_RESET_WHOLE,
    &options::proposed::pin::GET_BOOL_WHOLE,
    &input::proposed::pin::SET_MOUSE_STEERING_MODE_WHOLE,
    &input::proposed::pin::SET_DIRECT_MOUSE_STEERING_WHOLE,
    &input::proposed::pin::RESET_CURSOR_MODE_WHOLE,
    &player_controller::proposed::pin::REGISTER_INPUTS_WHOLE,
    &player_controller::proposed::pin::UPDATE_WHOLE,
    &player_controller::proposed::pin::INTEGRATE_WHOLE,
    &player_controller::proposed::pin::GET_TRANSFORM_WHOLE,
    &player_controller::proposed::pin::GET_VELOCITY_WHOLE,
    &player_controller::proposed::pin::GET_ACCELERATION_WHOLE,
    &player_controller::proposed::pin::SET_FLIGHT_ASSIST_WHOLE,
    &player_controller::proposed::pin::IN_HIGHWAY_OR_STOP_SHIP_IN_MENU_TEST_WHOLE,
    &navigation_controller::function::GET_TRANSFORM,
    &navigation_controller::function::GET_TRANSFORM_IMPL,
    &navigation_controller::proposed::pin::GET_VELOCITY_WHOLE,
    &navigation_controller::proposed::pin::GET_VELOCITY_IMPL_WHOLE,
    &navigation_controller::proposed::pin::GET_ACCELERATION_WHOLE,
    &player_controller::proposed::function::TAKE_FLIGHT,
    &player_controller::proposed::function::RELEASE_FLIGHT,
    &player_controller::proposed::pin::FRAME_UPDATE_WHOLE,
];

/// Stock mode's own pins in C's order (pstk_pin_table): the Flight Started and Stopped posts, the response curve,
/// the player handlers a replayed id may reach, the controller getter, the aim, the cursor ray, the ship, the
/// transform, and the code the stock view changes.
static STOCK_PINS: [&Function; 18] = [
    &player::proposed::pin::POST_FLIGHT_STARTED_WHOLE,
    &player::proposed::pin::POST_FLIGHT_STOPPED_WHOLE,
    &input_config::proposed::pin::RESPONSE_CURVE_WHOLE,
    &player::proposed::pin::INPUT_ACTION_HANDLER_WHOLE,
    &player::proposed::pin::INPUT_STATE_HANDLER_WHOLE,
    &game::proposed::pin::PLAYER_CONTROLLER_WHOLE,
    &player_shoot_controller::proposed::pin::AIM_WHOLE,
    &player_shoot_controller::proposed::pin::MANUAL_AIM_WHOLE,
    &player::proposed::pin::CAMERA_CURSOR_RAY_WHOLE,
    &player::proposed::pin::SHIP_WHOLE,
    &component::proposed::function::GET_WORLD_TRANSFORM,
    &player_controller::proposed::pin::UPDATE_COEFFICIENTS_WHOLE,
    &engine::proposed::pin::COCKPIT_FACTOR_WHOLE,
    &ship::proposed::pin::IS_PLAYER_SHIP_AND_CONTROLLER_BIT32_SET_WHOLE,
    &weapon::proposed::pin::AIM_INDICATOR_WANTED_WHOLE,
    &missile_launcher::proposed::pin::AIM_INDICATOR_WANTED_WHOLE,
    &camera::proposed::pin::IS_FLOATING_VIEW_WHOLE,
    &camera::proposed::pin::FOV_FACTOR_ENTRY,
];

/// True when every pin of `pins` holds; the first that fails goes to pin_failed_rva (C stops there).
fn all_hold(pins: &[&'static Function]) -> bool {
    for pin in pins {
        if !pin_ok(pin) {
            set_pin_failed_rva(pin.rva);
            return false;
        }
    }
    true
}

/// pnat_pins: the cursor prologue (X4's and the trampoline's copy), then 'native' mode's pins; checked once.
pub fn native_pins() -> bool {
    if pins_checked() == 0 {
        let mut ok = is(cursor_prologue_intact());
        if !ok {
            set_pin_failed_rva(player_controller::proposed::function::CURSOR_STEERING.rva);
        }
        ok = ok && all_hold(&NATIVE_PINS);
        set_pins_checked(if ok { 1 } else { -1 });
    }
    pins_checked() == 1
}

/// pstk_pins: stock mode's own pins; checked once (pstk_pins_checked: 1 held, -1 failed).
pub fn stock_pins() -> bool {
    if stock_pins_checked() == 0 {
        let ok = item_key_pins() != 0 && all_hold(&STOCK_PINS);
        set_stock_pins_checked(if ok { 1 } else { -1 });
    }
    stock_pins_checked() == 1
}
