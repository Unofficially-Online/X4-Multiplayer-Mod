//! The site table: the stacks of client-only allocations (X4 return addresses and routed bodies), and the pins of
//! the bodies.
use x4::CText;
use x4::data::{
    animation, component_factory, effect_object, effect_object_creator, fog_volume, game_render, holo_map,
    i_com, id_base, lens_flare, lua, memory, message_manager, mission_objective_scanner,
    nav_spline_calculator, player, positional, scene, stardust, start_menu, ui_controller, ui_element,
    x_phys,
};
use x4::facts::Function;

use super::types::{BodyPin, ROUTE_UI, ROUTE_VIEW, SiteRow};

/// The rows of the site table.
pub const SITE_COUNT: usize = 65;
/// The routed bodies the local lists' arm pins.
pub const BODY_COUNT: usize = 12;

/// A call that returns to `ret` and calls `target` (C's RID_CALL).
const fn call(ret: u32, target: &Function, route: u32) -> SiteRow {
    SiteRow { lo: ret, hi: ret, target: target.rva, route: route as u8, ui_move: 0 }
}

/// Every return address inside the body of `body` (C's RID_BODY).
const fn body(body: &Function, route: u32, ui_move: u8) -> SiteRow {
    SiteRow { lo: body.rva, hi: body.rva + body.size - 1, target: 0, route: route as u8, ui_move }
}

/// AssignNewID, the call most rows return from.
pub(super) const ASSIGN: &Function = &id_base::proposed::function::ASSIGN_NEW_ID;
/// The Positional constructor's first form.
const POSITIONAL: &Function = &positional::proposed::function::CONSTRUCT;
/// The Positional constructor's second form.
const POSITIONAL_SECOND: &Function = &positional::proposed::function::CONSTRUCT_SECOND;
/// A sphere shape record of X4's physics.
const SPHERE: &Function = &x_phys::proposed::function::CREATE_SPHERE_SHAPE_RECORD;

/// The site table, C's order (UI rows first; the route's order matters only for UI over view).
pub const SITES: [SiteRow; SITE_COUNT] = [
    // U::UIElement: both constructors' Positional calls, and the instance factory with what it makes.
    call(ui_element::proposed::CONSTRUCT_POSITIONAL_RETURN, POSITIONAL, ROUTE_UI),
    call(ui_element::proposed::CONSTRUCT_SECOND_POSITIONAL_RETURN, POSITIONAL_SECOND, ROUTE_UI),
    body(&ui_element::function::CREATE_INSTANCE, ROUTE_UI, 0),
    // U::HoloMap's constructors; U::CutsceneAnchor in the two factories.
    body(&holo_map::proposed::function::HOLOMAP_CONSTRUCT, ROUTE_UI, 0),
    body(&holo_map::proposed::function::HOLOMAP_CONSTRUCT_SECOND, ROUTE_UI, 0),
    call(
        component_factory::proposed::CREATE_CUTSCENE_ANCHOR_RETURN,
        &scene::proposed::function::CONSTRUCT,
        ROUTE_UI,
    ),
    call(
        component_factory::proposed::IMPORT_CUTSCENE_ANCHOR_RETURN,
        &scene::proposed::function::CONSTRUCT_SECOND,
        ROUTE_UI,
    ),
    // Lua::NotifyOn*: the UI's event listeners.
    call(lua::proposed::NOTIFY_ON_INCOMING_MISSILE_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_INVENTORY_WARES_ADDED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_PLAYER_FLIGHT_CONTROL_STARTED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_PLAYER_FLIGHT_CONTROL_STOPPED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_VOICE_OUTPUT_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_MISSION_INFO_UPDATE_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_MISSION_OBJECTIVE_BAR_UPDATE_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_SCAN_STARTED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_SCAN_FINISHED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_SCAN_ABORTED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_START_DIALOG_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_STOP_DIALOG_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_CUTSCENE_STOPPED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_CONVERSATION_FINISHED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_NOTIFICATION_FREED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_CHANGED_ENVIRONMENT_OBJECT_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_ACTIVE_WEAPON_GROUP_CHANGED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_CONVERSATION_STARTED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_CUTSCENE_READY_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_INCOMING_MAIL_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_MAIL_READ_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_MISSILE_LOCK_INITIATED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_MISSILE_LOCK_LOST_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_ONLINE_OPERATION_UPDATED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_PLAYER_ACTIVITY_CHANGED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_TELEPORT_SUCCEEDED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_WEAPON_GROUP_CHANGED_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(lua::proposed::NOTIFY_ON_SET_KNOWN_TO_PLAYER_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    // The cockpit animation listeners; Modules::StartMenu.
    call(animation::proposed::COCKPIT_ANIMATION_LISTENER_FIRST_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(animation::proposed::COCKPIT_ANIMATION_LISTENER_SECOND_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(animation::proposed::COCKPIT_ANIMATION_LISTENER_THIRD_ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    call(start_menu::proposed::ASSIGN_RETURN, ASSIGN, ROUTE_UI),
    // The UI controller's move (compute_ui_move, slot 6; not under the probe's frame) and the game render's
    // move (slot 10).
    body(&ui_controller::function::MOVE, ROUTE_UI, 1),
    body(&game_render::proposed::pin::MOVE_121C1F0, ROUTE_UI, 0),
    // UI::ICom: a message and what its start makes, CMessageManager::CreateSource, the message config listener.
    call(i_com::proposed::ICOM_MESSAGE_ASSIGN_RETURN, ASSIGN, ROUTE_VIEW),
    body(&i_com::proposed::function::ICOM_MESSAGE_START, ROUTE_VIEW, 0),
    body(&message_manager::proposed::function::CREATE_SOURCE, ROUTE_VIEW, 0),
    call(message_manager::proposed::CONFIG_LISTENER_ASSIGN_RETURN, ASSIGN, ROUTE_VIEW),
    // CMessageManager's listener of U::POIAddedEvent: a point of interest's action container.
    body(&message_manager::proposed::function::ON_POI_ADDED, ROUTE_VIEW, 0),
    // The manager's fourth way to that container: a player coming into a ship.
    body(&message_manager::proposed::function::ON_SHIP_ENTERED, ROUTE_VIEW, 0),
    // The fifth way: a script setting a player's target; the container is made at the first ask.
    body(&message_manager::proposed::function::ON_PLAYER_TARGET, ROUTE_VIEW, 0),
    // The sixth and last way (the mission objective scanner), the same first-time ask.
    body(&mission_objective_scanner::function::ADD_MESSAGE, ROUTE_VIEW, 0),
    // EffectObject, FogVolume, LensFlare, Stardust: the two constructors' Positional calls; EffectObjectCreator.
    call(effect_object::proposed::CREATE_POSITIONAL_RETURN, POSITIONAL, ROUTE_VIEW),
    call(effect_object::proposed::IMPORT_POSITIONAL_RETURN, POSITIONAL_SECOND, ROUTE_VIEW),
    call(fog_volume::proposed::CREATE_POSITIONAL_RETURN, POSITIONAL, ROUTE_VIEW),
    call(fog_volume::proposed::IMPORT_POSITIONAL_RETURN, POSITIONAL_SECOND, ROUTE_VIEW),
    call(lens_flare::proposed::CREATE_POSITIONAL_RETURN, POSITIONAL, ROUTE_VIEW),
    call(lens_flare::proposed::IMPORT_POSITIONAL_RETURN, POSITIONAL_SECOND, ROUTE_VIEW),
    call(stardust::proposed::CREATE_POSITIONAL_RETURN, POSITIONAL, ROUTE_VIEW),
    call(stardust::proposed::IMPORT_POSITIONAL_RETURN, POSITIONAL_SECOND, ROUTE_VIEW),
    call(effect_object_creator::proposed::CREATE_ASSIGN_RETURN, ASSIGN, ROUTE_VIEW),
    call(effect_object_creator::proposed::IMPORT_ASSIGN_RETURN, ASSIGN, ROUTE_VIEW),
    // AI::NavSplineCalculator's sweep test: its query sphere, made and deleted on a pathing worker.
    call(nav_spline_calculator::proposed::SWEEP_SPHERE_RETURN, SPHERE, ROUTE_VIEW),
    // The same pathing job's query box, made at its start and deleted on every way out.
    call(
        nav_spline_calculator::proposed::REQUEST_BOX_RETURN,
        &x_phys::proposed::function::CREATE_BOX_SHAPE_RECORD,
        ROUTE_VIEW,
    ),
    // The player entity's two query spheres: the local player's own.
    call(player::proposed::SCAN_SPHERE_FIRST_RETURN, SPHERE, ROUTE_VIEW),
    call(player::proposed::SCAN_SPHERE_SECOND_RETURN, SPHERE, ROUTE_VIEW),
    // The player camera's collision sphere: made when this client's own camera leaves the cockpit.
    call(player::proposed::CAMERA_MODE_CHANGED_SPHERE_RETURN, SPHERE, ROUTE_VIEW),
    call(player::proposed::CUTSCENE_STARTED_SPHERE_RETURN, SPHERE, ROUTE_VIEW),
];

/// The routed bodies whose bytes the local lists' arm checks (C's rid_local_bodies order).
pub const BODIES: [&Function; BODY_COUNT] = [
    &ui_element::function::CREATE_INSTANCE,
    &holo_map::proposed::function::HOLOMAP_CONSTRUCT,
    &holo_map::proposed::function::HOLOMAP_CONSTRUCT_SECOND,
    &i_com::proposed::function::ICOM_MESSAGE_START,
    &message_manager::proposed::function::ON_POI_ADDED,
    &message_manager::proposed::function::ON_SHIP_ENTERED,
    &message_manager::proposed::function::ON_PLAYER_TARGET,
    &mission_objective_scanner::function::ADD_MESSAGE,
    &message_manager::proposed::function::CREATE_SOURCE,
    &ui_controller::function::MOVE,
    &game_render::proposed::pin::MOVE_121C1F0,
    &memory::proposed::pin::ALLOCATE_161,
];

/// The body pins as C's tests read them (C's rid_local_bodies).
pub const BODY_PINS: [BodyPin; BODY_COUNT] = {
    let mut pins = [BodyPin { rva: 0, size: 0, sha: CText::of(c"") }; BODY_COUNT];
    let mut i = 0;
    while i < BODY_COUNT {
        pins[i] = BodyPin { rva: BODIES[i].rva, size: BODIES[i].size, sha: CText::from_c(BODIES[i].sha) };
        i += 1;
    }
    pins
};
