//! Region camera sites and pins, in the order used by the C callers, tests and status row.
//! Both builds use the same call order and the same generated function pins.
use x4::facts::Site;
use x4::{CText, Cell, data};

use super::site_tables::{CallSite, FieldAddress, JumpSite, LoadSite, Pin, direct, field, jump, load, pin};
use super::types::{group, object, row_group, slot};

/// A call fact that includes the original callee.
const fn call(site: &Site, group: u32, moves: [u8; 6]) -> CallSite {
    direct(site.rva, site.target, group, moves)
}

/// Load RAX.
const LOAD_RAX: [u8; 3] = [0x48, 0x8b, 0x05];
/// Load RCX.
const LOAD_RCX: [u8; 3] = [0x48, 0x8b, 0x0d];
/// Load RDX.
const LOAD_RDX: [u8; 3] = [0x48, 0x8b, 0x15];
/// Load R8.
const LOAD_R8: [u8; 3] = [0x4c, 0x8b, 0x05];
/// Load R9.
const LOAD_R9: [u8; 3] = [0x4c, 0x8b, 0x0d];

/// No register move.
const NO_MOVE: [u8; 6] = [0, 0, 0, 0, 0, 0];
/// R12 to R8.
const R12_TO_R8: [u8; 6] = [0x4d, 0x89, 0xe0, 0, 0, 0];
/// R12 to RCX.
const R12_TO_RCX: [u8; 6] = [0x4c, 0x89, 0xe1, 0, 0, 0];
/// R14 to RDX.
const R14_TO_RDX: [u8; 6] = [0x4c, 0x89, 0xf2, 0, 0, 0];
/// RSI to RCX.
const RSI_TO_RCX: [u8; 6] = [0x48, 0x89, 0xf1, 0, 0, 0];
/// RBP to R8.
const RBP_TO_R8: [u8; 6] = [0x49, 0x89, 0xe8, 0, 0, 0];
/// RSI to R8.
const RSI_TO_R8: [u8; 6] = [0x49, 0x89, 0xf0, 0, 0, 0];
/// Field scan frame and field in R8 and R9.
const SCAN_ARGUMENTS: [u8; 6] = [0x49, 0x89, 0xe0, 0x4d, 0x89, 0xe9];
/// RBX (record/object node) to R8 and R15 (resource area) to R9.
const RBX_TO_R8_R15_TO_R9: [u8; 6] = [0x49, 0x89, 0xd8, 0x4d, 0x89, 0xf9];

/// Loads in the order of the policy thunks. Read-only after initialization.
#[rustfmt::skip]
pub static LOADS: Cell<[LoadSite; 26]> = Cell::new([
    load(
        data::region_manager::proposed::site::RUN_PASS_CUTSCENE_LOAD_SITE.rva, LOAD_R9, slot::MANAGER,
        group::REGION, object::NONE,
    ),
    load(
        data::region_manager::proposed::site::RUN_PASS_CUTSCENE_LOAD2_SITE.rva, LOAD_R9, slot::MANAGER,
        group::REGION, object::NONE,
    ),
    load(
        data::camera::site::GET_CACHED_POSITION_CUTSCENE_LOAD_SITE.rva, LOAD_RCX, slot::MANAGER,
        group::REGION, object::NONE,
    ),
    load(
        data::field::site::MOVE_CUTSCENE_LOAD_SITE.rva, LOAD_RCX, slot::MANAGER, group::FIELDS,
        object::NONE,
    ),
    load(
        data::effect_field::proposed::site::MOVE_UNIVERSE_LOAD_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::FIELDS, object::NONE,
    ),
    load(
        data::effect_field::proposed::site::MOVE_UNIVERSE_LOAD2_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::FIELDS, object::NONE,
    ),
    load(
        data::volumetric_cloud_field::proposed::site::MOVE_UNIVERSE_LOAD_SITE.rva, LOAD_RAX,
        slot::UNIVERSE, group::FIELDS, object::NONE,
    ),
    load(
        data::mass_traffic::site::TEST_NEAR_CAMERA_CUTSCENE_LOAD_SITE.rva, LOAD_RAX, slot::MANAGER,
        group::TRAFFIC, object::R12,
    ),
    load(
        data::mass_traffic::site::TEST_NEAR_CAMERA_CUTSCENE_LOAD2_SITE.rva, LOAD_RAX, slot::MANAGER,
        group::TRAFFIC, object::R12,
    ),
    load(
        data::mass_traffic::proposed::site::TEST_NEAR_CAMERA_CUTSCENE_LOAD3_SITE.rva, LOAD_R8,
        slot::MANAGER, group::TRAFFIC, object::R12,
    ),
    load(
        data::mass_traffic::proposed::site::UPDATE_OBJECT_UNIVERSE_LOAD_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::TRAFFIC, object::R12_TRAFFIC,
    ),
    load(
        data::mass_traffic::site::UPDATE_OBJECT_CUTSCENE_LOAD_SITE.rva, LOAD_RAX, slot::MANAGER,
        group::TRAFFIC, object::R12_TRAFFIC,
    ),
    load(
        data::zone::proposed::site::UPDATE_TEMP_COMPONENTS_UNIVERSE_LOAD_SITE.rva, LOAD_RAX,
        slot::UNIVERSE, group::TRAFFIC, object::RDI,
    ),
    load(
        data::zone::proposed::site::UPDATE_TEMP_COMPONENTS_UNIVERSE_LOAD2_SITE.rva, LOAD_RAX,
        slot::UNIVERSE, group::TRAFFIC, object::RDI,
    ),
    load(
        data::zone::site::UPDATE_TEMP_COMPONENTS_CUTSCENE_LOAD_SITE.rva, LOAD_RDX, slot::MANAGER,
        group::TRAFFIC, object::RDI,
    ),
    load(
        data::camera::site::GET_ACTIVE_OFFSET_CUTSCENE_LOAD_SITE.rva, LOAD_RCX, slot::MANAGER,
        group::EFFECTS, object::NONE,
    ),
    load(
        data::highway::proposed::site::MOVE_UNIVERSE_LOAD_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::HIGHWAY, object::RDI,
    ),
    load(
        data::highway::proposed::site::MOVE_UNIVERSE_LOAD2_SITE.rva, LOAD_RCX, slot::UNIVERSE,
        group::HIGHWAY, object::RDI,
    ),
    load(
        data::zone::site::GET_PHYSICS_SCENE_CUTSCENE_LOAD_SITE.rva, LOAD_RCX, slot::MANAGER2,
        group::SCENES, object::NONE,
    ),
    load(
        data::highway::site::GET_PHYSICS_SCENE_CUTSCENE_LOAD_SITE.rva, LOAD_RCX, slot::MANAGER2,
        group::SCENES, object::NONE,
    ),
    load(
        data::highway::site::GET_PHYSICS_SCENE_CUTSCENE_LOAD2_SITE.rva, LOAD_RCX, slot::MANAGER2,
        group::SCENES, object::NONE,
    ),
    load(
        data::object::proposed::site::SET_PARENT_UNIVERSE_LOAD_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::CONTEXT, object::NONE,
    ),
    load(
        data::region_manager::proposed::site::RENDER_PASS_UNIVERSE_LOAD_SITE.rva, LOAD_RAX, slot::UNIVERSE,
        group::FIELD_FILL, object::NONE,
    ),
    load(
        data::mass_traffic::site::RENDER_NETWORK_CUTSCENE_LOAD_SITE.rva, LOAD_RAX, slot::MANAGER,
        group::TRAFFIC_VIEWS, object::NONE,
    ),
    load(
        data::mass_traffic::proposed::site::RENDER_NETWORK_UNIVERSE_LOAD_SITE.rva, LOAD_RAX,
        slot::UNIVERSE, group::TRAFFIC_VIEWS, object::NONE,
    ),
    load(
        data::effect_object::site::VISIBLE_DISTANCE_SETTINGS_LOAD_SITE.rva, LOAD_RAX, slot::SETTINGS,
        group::EFFECTS, object::NONE,
    ),
]);

/// Call sites in stub order. Read-only after initialization.
#[rustfmt::skip]
pub static CALL_SITES: Cell<[CallSite; 137]> = Cell::new([
    call(&data::field::proposed::site::MOVE_CAMERA_ZONE_SITE, group::FIELDS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::TEST_NEAR_CAMERA_CLUSTER_SITE, group::TRAFFIC, R12_TO_R8),
    direct(
        data::mass_traffic::proposed::site::UPDATE_OBJECT_ACTIVE_CAMERA_SITE.rva,
        data::camera::proposed::pin::GET_ACTIVE.rva, group::TRAFFIC, R12_TO_RCX,
    ),
    call(&data::effect_object::proposed::site::SPAWN_CREATE_CREATOR_SITE, group::EFFECT_ROWS, NO_MOVE),
    call(&data::universe::proposed::site::FRAME_UPDATE_ANCHOR_CONTROLLABLE_SITE, group::HIGHWAY, NO_MOVE),
    call(&data::universe::proposed::site::FRAME_UPDATE_ANCHOR_CONTROLLABLE2_SITE, group::HIGHWAY, NO_MOVE),
    call(&data::zone::proposed::site::GET_PHYSICS_SCENE_CAMERA_SECTOR_SITE, group::SCENES, NO_MOVE),
    call(&data::highway::proposed::site::GET_PHYSICS_SCENE_CAMERA_ZONE_SITE, group::SCENES, NO_MOVE),
    direct(
        data::highway::proposed::site::GET_PHYSICS_SCENE_ACTIVE_CAMERA_SITE.rva,
        data::camera::proposed::pin::GET_ACTIVE.rva, group::SCENES, NO_MOVE,
    ),
    call(&data::highway::proposed::site::GET_PHYSICS_SCENE_CAMERA_SECTOR_SITE, group::SCENES, NO_MOVE),
    call(&data::highway::proposed::site::GET_PHYSICS_SCENE_CAMERA_SECTOR2_SITE, group::SCENES, NO_MOVE),
    call(&data::object::proposed::site::SET_PARENT_CAMERA_EVENTS_SITE, group::CONTEXT, NO_MOVE),
    call(&data::mass_traffic::proposed::site::TEST_NEAR_CAMERA_OFFSET_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::UPDATE_OBJECT_CAMERA_TRANSFORM_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::SWITCH_ON_PASS_SWITCH_ON_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::UPDATE_SWITCH_ON_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::UPDATE_SWITCH_ON2_SITE, group::POLICY, NO_MOVE),
    call(&data::traffic_object::proposed::site::BUILD_LANES_COLLECT_SITE, group::POLICY, NO_MOVE),
    call(&data::physics::proposed::site::BODY_UPDATE_SHAPE_REFRESH_SITE, group::SHAPE_REFRESH, NO_MOVE),
    call(&data::physics::proposed::site::SHAPE_REFRESH_INTERVAL_SITE, group::SHAPE_REFRESH, NO_MOVE),
    direct(
        data::ship_extra_small::proposed::site::WANTS_BODY_EXTERNAL_VIEW_SITE.rva,
        data::camera::proposed::rva::IS_EXTERNAL_VIEW, row_group::XS, NO_MOVE,
    ),
    call(&data::ship_extra_small::proposed::site::WANTS_BODY_CAMERA_DISTANCE_SITE, row_group::XS, NO_MOVE),
    call(&data::crystal::proposed::site::RESPAWN_PASS_CAMERA_DISTANCE_SITE, row_group::MINING, NO_MOVE),
    call(
        &data::highway_booster::proposed::site::SELECT_VALUE_BY_CAMERA_SHIP_INSIDE_CALL_CAMERA_ANCHOR_SHIP,
        row_group::PROBE, NO_MOVE,
    ),
    call(&data::highway_scene::proposed::site::UPDATE_CALL_CAMERA, row_group::PROBE, NO_MOVE),
    call(
        &data::highway_scene::proposed::site::CAMERA_SHIP_IS_IN_HIGHWAY_CALL_CAMERA_ANCHOR_SHIP,
        row_group::PROBE, NO_MOVE,
    ),
    call(&data::highway_scene::proposed::site::SPEED_SCALE_CALL_CAMERA, row_group::PROBE, NO_MOVE),
    call(&data::highway_scene::proposed::site::BOOSTERS_CALL_CAMERA, row_group::PROBE, NO_MOVE),
    call(
        &data::highway_scene_controller::proposed::site::POSE_AT_TIME_CALL_CAMERA_ANCHOR_SHIP,
        row_group::PROBE, NO_MOVE,
    ),
    direct(
        data::highway_scene_controller::site::VELOCITY_AT_TIME_CALL_CAMERA_ANCHOR_SHIP.rva,
        data::camera::proposed::function::GET_ANCHOR_CONTROLLABLE.rva, row_group::PROBE, NO_MOVE,
    ),
    call(
        &data::highway_ship_controller::proposed::site::SHIP_POSE_AT_TIME_CALL_CAMERA_ANCHOR_SHIP,
        row_group::PROBE, NO_MOVE,
    ),
    direct(
        data::highway_ship_controller::site::SHIP_VELOCITY_AT_TIME_CALL_CAMERA_ANCHOR_SHIP.rva,
        data::camera::proposed::function::GET_ANCHOR_CONTROLLABLE.rva, row_group::PROBE, NO_MOVE,
    ),
    call(&data::highway_booster::proposed::site::UPDATE_CAMERA_OFFSET_SITE, row_group::PROBE, NO_MOVE),
    call(&data::highway_booster::proposed::site::UPDATE_CAMERA_VECTOR_SITE, row_group::PROBE, NO_MOVE),
    call(&data::zone::proposed::site::LINE_OF_SIGHT_CAMERA_OFFSET_SITE, row_group::PROBE, NO_MOVE),
    call(&data::ship_extra_small::proposed::site::WANTS_BODY_SOFT_TARGET_SITE, row_group::XS, RSI_TO_RCX),
    call(&data::highway::proposed::site::MOVE_CAMERA_OFFSET_SITE, row_group::HIGHWAY_ROWS, NO_MOVE),
    call(&data::highway::proposed::site::MOVE_SET_PARAMETER_SITE, row_group::HIGHWAY_ROWS, NO_MOVE),
    call(&data::universe::proposed::site::FRAME_UPDATE_SET_PARAMETER_SITE, row_group::HIGHWAY_ROWS, NO_MOVE),
    call(&data::sound::site::START_PITCH_DRAW_SITE, group::SOUND, NO_MOVE),
    call(&data::sound::proposed::site::START_SAMPLE_CHOICE_SITE, group::SOUND, NO_MOVE),
    call(&data::universe::site::FRAME_UPDATE_SCENE_B_STEP_SITE, group::VIEW_SCENES, NO_MOVE),
    call(&data::region_entry::proposed::site::REFRESH_RESOURCE_AREA_SITE, group::FIELD_FILL, NO_MOVE),
    call(&data::region_manager::proposed::site::RENDER_PASS_REFRESH_SITE, group::FIELD_FILL, NO_MOVE),
    call(&data::zone::proposed::site::MOVE_TRAFFIC_UPDATE_A_SITE, group::TRAFFIC_ROWS, NO_MOVE),
    call(&data::zone::proposed::site::MOVE_TRAFFIC_UPDATE_B_SITE, group::TRAFFIC_ROWS, R14_TO_RDX),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_QUEUE_SITE, group::TRAFFIC_ROWS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_TRANSFORM_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_TRANSFORM2_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_TRANSFORM3_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_FILTER_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_FILTER2_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_SHIP_FILTERS_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_OBJECT_DRAW_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::camera::proposed::site::POST_EVENTS_SCENE_ANCHOR_SITE, group::VIEW_SCENES, NO_MOVE),
    call(&data::zone::site::UPDATE_TEMP_COMPONENTS_TRANSFORM_SITE, group::TRAFFIC_ROWS, NO_MOVE),
    call(&data::effect_object::proposed::site::CREATE_CAMERA_OFFSET_SITE, group::POLICY, RBP_TO_R8),
    call(&data::region_manager::proposed::site::RUN_PASS_CACHED_SECTOR_SITE, group::REGION, NO_MOVE),
    call(&data::region_manager::proposed::site::RUN_PASS_CACHED_CLUSTER_SITE, group::REGION, NO_MOVE),
    call(&data::region_manager::proposed::site::RUN_PASS_CACHED_POSITION_SITE, group::REGION, NO_MOVE),
    call(&data::field::proposed::site::MOVE_CAMERA_OFFSET_SITE, group::FIELD_FILL, NO_MOVE),
    call(&data::field::site::MOVE_TRANSFORM_SITE, group::FIELD_FILL, RSI_TO_R8),
    call(&data::region_manager::proposed::site::RUN_PASS_CALL_SITE, group::FIELD_STORES, NO_MOVE),
    call(&data::region_manager::proposed::site::RUN_REMOVED_FIELDS_SITE, group::FIELD_STORES, NO_MOVE),
    call(&data::region_manager::proposed::site::RUN_PASS_GENERATE_SITE, group::FIELD_STORES, NO_MOVE),
    call(&data::region::proposed::site::GENERATE_ENTRY_EXCLUDE_SITE, group::FIELD_STORES, NO_MOVE),
    call(&data::field::proposed::site::REMOVE_OBJECT_RETURN_RECORD_SITE, group::FIELD_STORES, NO_MOVE),
    call(&data::effect_field::proposed::site::MOVE_DISTANCE_SITE, group::REGION, NO_MOVE),
    call(&data::region::proposed::site::GENERATE_ENTRY_DENSITY_SITE, group::FIELD_SCAN, SCAN_ARGUMENTS),
    direct(0x008b_e887, data::component::proposed::function::GET_CAMERA_DISTANCE_SQ.rva,
        group::TRAFFIC_ROWS, NO_MOVE),
    direct(0x0084_2a58, data::mass_traffic::proposed::function::RENDER_NETWORK.rva,
        group::TRAFFIC_PASS, NO_MOVE),
    call(&data::field::proposed::site::RESOURCE_OBJECT_FIELD_YIELD_FLOAT_SITE, group::FIELD_FILL, NO_MOVE),
    call(&data::region_store::proposed::site::AREA_ACTIVATE_FIELD_SITE, group::FIELD_FILL, NO_MOVE),
    call(&data::field::proposed::site::RESOURCE_OBJECT_FIELD_AREA_RECORD_PROB_SITE, group::FIELD_FILL, RBX_TO_R8_R15_TO_R9),
    call(&data::field::proposed::site::RESOURCE_OBJECT_FIELD_AREA_OBJECT_PROB_SITE, group::FIELD_FILL, RBX_TO_R8_R15_TO_R9),
    call(&data::mass_traffic::proposed::site::UPDATE_OBJECT_TRANSFORM_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::MEMBER_GET_PLACE_TRANSFORM_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM1_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM2_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM3_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM4_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM5_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM6_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM7_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM8_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::JOB_DISTANCE_TRANSFORM1_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::JOB_DISTANCE_TRANSFORM2_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM9_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_TRANSFORM10_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::NETWORK_TRANSFORM_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::SHIP_LANE_TRANSFORM_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_FILTER0_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_FILTER1_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_FILTER2_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_FILTER3_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_FILTER4_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_EMPLACE1_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_EMPLACE2_SITE, group::POLICY, NO_MOVE),
    call(&data::mass_traffic::proposed::site::BUILD_LANES_WP_EMPLACE3_SITE, group::POLICY, NO_MOVE),
    call(&data::ship_extra_small::proposed::site::WANTS_BODY_PLAYER_DISTANCE_SITE, row_group::XS, NO_MOVE),
    call(&data::ship_extra_small::proposed::site::WANTS_BODY_PLAYER_SHIP_DISTANCE_SITE, row_group::XS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::RENDER_NETWORK_NEAR_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic_update_task::proposed::site::RUN_NEAR_SITE, group::TRAFFIC_PASS, NO_MOVE),
    call(&data::mass_traffic::proposed::site::REPAIR_BOX_SITE, group::POLICY, NO_MOVE),
    call(&data::sector::proposed::site::FREE_PLACE_INTO_ZONE_SITE, group::POLICY, NO_MOVE),
    call(&data::sector::proposed::site::FREE_PLACE_OUT_OF_ZONE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::FREE_PLACE_RESERVED_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::RESERVED_PLACE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::SIGHT_FROM_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::SIGHT_TO_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::SURFACE_OF_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::SURFACE_TOWARDS_A_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::SURFACE_TOWARDS_B_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_PLACE_INTO_SECTOR_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_PLACE_INTO_ZONE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_GOAL_IN_ZONE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_SHIP_IN_ZONE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_SHIP_FROM_GOAL_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_THING_ON_WAY_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_AHEAD_A_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_TO_AHEAD_B_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_DOCKING_PLACE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_APPROACH_A_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::MOVE_APPROACH_B_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::DOCKING_APPROACH_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::PARKING_A_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::PARKING_B_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::PARKING_C_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::PARKING_D_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::ATTACH_PLACE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::DETACH_PLACE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::QUADRANT_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::AREA_OBSTRUCTED_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::BUILD_PLACE_FREE_SITE, group::POLICY, NO_MOVE),
    call(&data::script_action::proposed::site::TRAFFIC_PLACE_SITE, group::POLICY, NO_MOVE),
    call(&data::zone::proposed::site::DROP_PLACE_ONE_THING_SITE, group::POLICY, NO_MOVE),
    call(&data::zone::proposed::site::DROP_PLACE_EACH_THING_SITE, group::POLICY, NO_MOVE),
]);

/// Jumps in the order checked by the ownership pass. Read-only after initialization.
#[rustfmt::skip]
pub static JUMP_SITES: Cell<[JumpSite; 12]> = Cell::new([
    jump(
        data::mining::proposed::site::FIND_REGION_OBJECT_PLAYER_LOAD_SITE.rva,
        data::mining::proposed::FIND_REGION_OBJECT_PLAYER_LOAD_RESUME,
        [0x48, 0x8b, 0x05, 0xa7, 0x13, 0x59, 0x03], row_group::MINING,
    ),
    jump(
        data::highway_flight_control_model::proposed::site::INIT_SPEED_MULTIPLIER_SITE.rva,
        data::highway_flight_control_model::proposed::INIT_SPEED_MULTIPLIER_RESUME,
        [0x48, 0xb8, 0x2d, 0x7f, 0x95, 0x4c, 0x2d], group::HIGHWAY_SPEED,
    ),
    jump(
        data::highway_flight_control_model::proposed::site::STEP_WOBBLE_SEED_SITE.rva,
        data::highway_flight_control_model::proposed::STEP_WOBBLE_SEED_RESUME,
        [0x48, 0x8b, 0x48, 0x08, 0x48, 0x89, 0x4c], group::HIGHWAY_SPEED,
    ),
    jump(
        data::highway_flight_control_model::proposed::site::STEP_BUMP_SEED_SITE.rva,
        data::highway_flight_control_model::proposed::STEP_BUMP_SEED_RESUME,
        [0x48, 0x8b, 0x51, 0x08, 0x48, 0x85, 0xd2], group::HIGHWAY_SPEED,
    ),
    jump(
        data::mass_traffic::proposed::site::RENDER_EARLY_QUEUE_SITE.rva,
        data::mass_traffic::proposed::RENDER_OBJECT_VIEW_TEST_RESUME,
        [0xff, 0x50, 0x48, 0x84, 0xc0, 0x75, 0x12], group::TRAFFIC_ROWS,
    ),
    jump(
        data::mass_traffic::proposed::site::RENDER_HOOK_SITE.rva,
        data::mass_traffic::proposed::RENDER_OBJECT_HOOK_RESUME,
        [0x41, 0x0f, 0x28, 0xd4, 0x48, 0x8b, 0xd6], group::TRAFFIC_PASS,
    ),
    jump(
        data::fpc::site::WALKING_UPDATE_SCENE_A_LOAD_SITE.rva,
        data::fpc::proposed::WALKING_UPDATE_SCENE_A_LOAD_RESUME,
        [0x48, 0x8b, 0x1d, 0xc0, 0x09, 0xb7, 0x02], group::VIEW_SCENES,
    ),
    jump(
        data::fpc::site::PLACEMENT_SCENE_A_LOAD_SITE.rva,
        data::fpc::proposed::PLACEMENT_SCENE_A_LOAD_RESUME, [0x48, 0x8b, 0x1d, 0xcf, 0xda, 0xb6, 0x02],
        group::VIEW_SCENES,
    ),
    jump(
        data::region::proposed::site::GENERATE_ENTRY_ZONE_SECTOR_SITE.rva,
        data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_WALK, [0xf7, 0x84, 0x30, 0x1c, 0x01, 0, 0],
        group::REGION_SIM,
    ),
    jump(
        data::region::proposed::site::GENERATE_ENTRY_ZONE_REMOVED_SITE.rva,
        data::region::proposed::GENERATE_ENTRY_ZONE_REMOVED_KEEP, [0xf7, 0x84, 0x01, 0x1c, 0x01, 0, 0],
        group::REGION_SIM,
    ),
    jump(
        data::mass_traffic::proposed::site::RENDER_START_TIME_SITE.rva,
        data::mass_traffic::proposed::RENDER_OBJECT_START_TIME_RESUME,
        [0xf2, 0x41, 0x0f, 0x10, 0x97, 0xe8, 0x00], group::TRAFFIC_PASS,
    ),
    jump(
        data::mass_traffic::proposed::site::RENDER_END_TIME_SITE.rva,
        data::mass_traffic::proposed::RENDER_OBJECT_END_TIME_RESUME,
        [0xf2, 0x45, 0x0f, 0x11, 0xa7, 0xe8, 0x00], group::TRAFFIC_PASS,
    ),
]);

/// Code checks in first-failure order. Read-only after initialization.
#[rustfmt::skip]
pub static PINS: Cell<[Pin; 222]> = Cell::new([
    pin(&data::region_manager::proposed::function::RUN_PASS, group::REGION),
    pin(&data::camera::proposed::function::GET_CACHED_POSITION, group::REGION),
    pin(&data::camera::proposed::function::GET_CACHED_TRANSFORM, group::REGION),
    pin(&data::field::proposed::function::MOVE, group::FIELDS),
    pin(&data::effect_field::proposed::function::MOVE, group::FIELDS),
    pin(&data::volumetric_cloud_field::proposed::function::MOVE, group::FIELDS),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::FIELDS),
    pin(&data::camera::proposed::function::GET_ZONE, group::FIELDS),
    pin(&data::camera::proposed::function::GET_CACHED_TRANSFORM, group::FIELDS),
    pin(&data::mass_traffic::proposed::function::TEST_NEAR_CAMERA, group::TRAFFIC),
    pin(&data::mass_traffic::proposed::function::UPDATE_OBJECT, group::TRAFFIC),
    pin(&data::zone::proposed::pin::UPDATE_TEMP_COMPONENTS_CAMERA_BLOCK, group::TRAFFIC),
    pin(&data::camera::proposed::function::GET_CLUSTER, group::TRAFFIC),
    pin(&data::camera::proposed::pin::GET_ACTIVE, group::TRAFFIC),
    pin(&data::component::proposed::function::GET_CAMERA_DISTANCE_SQ, group::TRAFFIC),
    pin(&data::component::proposed::pin::GET_CAMERA_OFFSET, group::TRAFFIC),
    pin(&data::component::proposed::pin::GET_CACHED_OFFSET_TO_CAMERA, group::TRAFFIC),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::TRAFFIC),
    pin(&data::camera::proposed::function::GET_CACHED_TRANSFORM, group::TRAFFIC),
    pin(&data::camera::proposed::function::GET_ACTIVE_OFFSET, group::EFFECTS),
    pin(&data::effect_object::proposed::pin::CREATE_CULL_BLOCK, group::EFFECTS),
    pin(&data::effect_object::proposed::pin::CREATE_CULL_BLOCK, group::POLICY),
    pin(&data::camera::proposed::function::GET_ACTIVE_OFFSET, group::POLICY),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::POLICY),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::EFFECTS),
    pin(&data::effect_object::proposed::pin::VISIBLE_DISTANCE_BLOCK, group::EFFECTS),
    pin(&data::effect_object::proposed::pin::SPAWN_CREATOR_CALL_BLOCK, group::EFFECT_ROWS),
    pin(&data::effect_object::proposed::function::CREATOR_CREATE, group::EFFECT_ROWS),
    pin(&data::highway::proposed::pin::MOVE, group::HIGHWAY),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::HIGHWAY),
    pin(&data::camera::proposed::function::GET_ANCHOR_CONTROLLABLE, group::HIGHWAY),
    pin(&data::universe::proposed::pin::FRAME_UPDATE_HIGHWAY_BLOCK, group::HIGHWAY),
    pin(&data::highway::proposed::pin::SET_SPLINE_PARAMETER, group::HIGHWAY),
    pin(&data::zone::proposed::function::GET_PHYSICS_SCENE, group::SCENES),
    pin(&data::highway::proposed::function::GET_PHYSICS_SCENE, group::SCENES),
    pin(&data::camera::proposed::function::GET_SECTOR, group::SCENES),
    pin(&data::camera::proposed::function::GET_ZONE, group::SCENES),
    pin(&data::camera::proposed::pin::GET_ACTIVE, group::SCENES),
    pin(&data::object::proposed::pin::SET_PARENT_CAMERA_TEST_BLOCK, group::CONTEXT),
    pin(&data::camera::proposed::pin::POST_EVENTS_97DFF0, group::CONTEXT),
    pin(&data::camera::proposed::pin::POST_EVENTS_CAMERA_COMPARE_BLOCK, group::CONTEXT),
    pin(&data::zone::proposed::function::UPDATE_TEMP_COMPONENTS, group::POLICY),
    pin(&data::mass_traffic::proposed::function::TEST_NEAR_CAMERA, group::POLICY),
    pin(&data::mass_traffic::proposed::function::UPDATE_OBJECT, group::POLICY),
    pin(&data::component::function::TRANSFORM_RELATIVE_TO, group::POLICY),
    pin(&data::mass_traffic::proposed::function::SWITCH_ON_PASS, group::POLICY),
    pin(&data::mass_traffic::proposed::function::UPDATE, group::POLICY),
    pin(&data::traffic_object::proposed::function::BUILD_LANES, group::POLICY),
    pin(&data::physics::proposed::pin::BODY_UPDATE_SHAPE, group::SHAPE_REFRESH),
    pin(&data::physics::proposed::function::SHAPE_REFRESH, group::SHAPE_REFRESH),
    pin(&data::physics::proposed::function::SHAPE_REFRESH_INTERVAL, group::SHAPE_REFRESH),
    pin(&data::mining::proposed::function::FIND_REGION_OBJECT, row_group::MINING),
    pin(&data::ship_extra_small::proposed::function::WANTS_BODY, row_group::XS),
    pin(&data::crystal::proposed::pin::RESPAWN_PASS, row_group::MINING),
    pin(&data::highway_booster::proposed::function::UPDATE, row_group::PROBE),
    pin(&data::highway_scene::proposed::pin::HELPER_ANCHOR_BLOCK, row_group::PROBE),
    pin(&data::highway_scene::proposed::pin::UPDATE_ANCHOR_BLOCK, row_group::PROBE),
    pin(&data::highway_scene::proposed::pin::CAMERA_SHIP_IS_IN_HIGHWAY_ANCHOR_BLOCK_BYTES, row_group::PROBE),
    pin(&data::highway_scene::proposed::pin::SPEED_SCALE_ANCHOR_BLOCK, row_group::PROBE),
    pin(&data::highway_scene::proposed::pin::BOOSTERS_ANCHOR_BLOCK, row_group::PROBE),
    pin(&data::highway_scene_controller::pin::POSE_AT_TIME_CAMERA_SHIP_ANCHOR_BLOCK_BYTES, row_group::PROBE),
    pin(
        &data::highway_scene_controller::pin::VELOCITY_AT_TIME_CAMERA_SHIP_ANCHOR_BLOCK_BYTES,
        row_group::PROBE,
    ),
    pin(&data::highway_ship_controller::pin::POSE_AT_TIME_CAMERA_SHIP_ANCHOR_BLOCK_BYTES, row_group::PROBE),
    pin(
        &data::highway_ship_controller::pin::VELOCITY_AT_TIME_CAMERA_SHIP_ANCHOR_BLOCK_BYTES,
        row_group::PROBE,
    ),
    pin(&data::zone::proposed::pin::LINE_OF_SIGHT_CAMERA_BLOCK, row_group::PROBE),
    pin(&data::highway::proposed::pin::MOVE, row_group::HIGHWAY_ROWS),
    pin(&data::universe::proposed::pin::FRAME_UPDATE_HIGHWAY_BLOCK, row_group::HIGHWAY_ROWS),
    pin(&data::highway::proposed::pin::SET_SPLINE_PARAMETER, row_group::HIGHWAY_ROWS),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, row_group::HIGHWAY_ROWS),
    pin(&data::highway_flight_control_model::proposed::function::INIT, group::HIGHWAY_SPEED),
    pin(&data::highway_flight_control_model::proposed::pin::STEP_SEED_BLOCK, group::HIGHWAY_SPEED),
    pin(&data::sound::proposed::pin::START_PITCH_BLOCK, group::SOUND),
    pin(&data::sound::proposed::pin::START_CHOICE_BLOCK, group::SOUND),
    pin(&data::random::proposed::function::I32, group::SOUND),
    pin(&data::physics::proposed::function::SCENE_CREATE, group::VIEW_SCENES),
    pin(&data::physics::proposed::function::SCENE_ANCHOR, group::VIEW_SCENES),
    pin(&data::universe::proposed::pin::FRAME_UPDATE_SCENE_B_STEP_BLOCK, group::VIEW_SCENES),
    pin(&data::camera::proposed::pin::POST_EVENTS_SCENE_ANCHOR_BLOCK, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::WALKING_UPDATE_SCENE_A_BLOCK, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::PLACEMENT_SCENE_A_BLOCK, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::CHARACTER_CREATE_BLOCK, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::CHARACTER_CREATE_SCENE_BLOCK, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::WALKING_UPDATE_CHARACTER_BLOCK, group::VIEW_SCENES),
    pin(&data::physics::proposed::pin::CHARACTER_CREATE_BLOCK, group::VIEW_SCENES),
    pin(&data::physics::proposed::pin::CHARACTER_CREATE_BODY_BLOCK, group::VIEW_SCENES),
    pin(&data::physics::proposed::pin::CHARACTER_CREATE_TAIL_BLOCK, group::VIEW_SCENES),
    pin(&data::physics::proposed::function::CHARACTER_SETTINGS, group::VIEW_SCENES),
    pin(&data::physics::proposed::pin::CHARACTER_HOLDER_BLOCK, group::VIEW_SCENES),
    pin(&data::physics::proposed::pin::CHARACTER_RELEASE, group::VIEW_SCENES),
    pin(&data::physics::proposed::function::CHARACTER_SET_POSITION, group::VIEW_SCENES),
    pin(&data::fpc::proposed::pin::WALKING_UPDATE_POSITION_BLOCK, group::VIEW_SCENES),
    pin(&data::random::proposed::pin::FLOAT_RANGE_WHOLE, group::SOUND),
    pin(&data::region_manager::proposed::pin::RENDER_PASS_NODE_WALK_BLOCK, group::FIELD_FILL),
    pin(&data::region_manager::proposed::pin::RENDER_PASS_INSERT_BLOCK, group::FIELD_FILL),
    pin(&data::region_record::proposed::pin::GET_POSITION, group::FIELD_FILL),
    pin(&data::region_entry::proposed::function::REFRESH, group::FIELD_FILL),
    pin(&data::std::proposed::function::TREE_EMPLACE_HINT, group::FIELD_FILL),
    pin(&data::std::proposed::function::TREE_NEW_NODE, group::FIELD_FILL),
    pin(&data::std::proposed::pin::TREE_CONSTRUCT_VALUE, group::FIELD_FILL),
    pin(&data::std::proposed::pin::FREE_NODE, group::FIELD_FILL),
    pin(&data::std::proposed::function::FREE, group::FIELD_FILL),
    pin(&data::region::proposed::function::GET_RESOURCE_AREA, group::FIELD_FILL),
    pin(&data::mass_traffic::proposed::function::RENDER_NETWORK, group::TRAFFIC_VIEWS),
    pin(&data::mass_traffic::proposed::function::RENDER_OBJECT, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::pin::RENDER_OBJECT_WINDOW_BLOCK, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::pin::RENDER_OBJECT_QUEUE_BLOCK, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::pin::RENDER_OBJECT_TAIL_BLOCK, group::TRAFFIC_ROWS),
    pin(&data::zone::proposed::pin::MOVE_TRAFFIC_CALLS_BLOCK, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::function::ZONE_UPDATE_A, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::function::ZONE_UPDATE_B, group::TRAFFIC_ROWS),
    pin(&data::traffic_object::proposed::function::PENDING_INSERT, group::TRAFFIC_ROWS),
    pin(&data::zone::proposed::pin::UPDATE_TEMP_COMPONENTS_CAMERA_BLOCK, group::TRAFFIC_ROWS),
    pin(&data::component::proposed::function::GET_CAMERA_DISTANCE_SQ, group::TRAFFIC_ROWS),
    pin(&data::mass_traffic::proposed::function::RENDER_NETWORK, group::TRAFFIC_PASS),
    pin(&data::mass_traffic::proposed::function::PLACE_FILTER, group::TRAFFIC_PASS),
    pin(&data::mass_traffic::proposed::function::SHIP_UPDATE_FILTERS, group::TRAFFIC_PASS),
    pin(&data::mass_traffic_update_task::proposed::pin::RUN_ZONE_UPDATE, group::TRAFFIC_PASS),
    pin(&data::component::proposed::function::GET_CACHED_SECTOR, group::REGION),
    pin(&data::component::proposed::function::GET_CACHED_CLUSTER, group::REGION),
    pin(&data::component::proposed::function::FIND_CACHED_ANCESTOR, group::REGION),
    pin(&data::effect_field::proposed::function::MOVE, group::REGION),
    pin(&data::component::proposed::function::CACHED_DISTANCE_SQ_TO, group::REGION),
    pin(&data::field::proposed::function::MOVE, group::FIELD_FILL),
    pin(&data::camera::proposed::pin::GET_OFFSET_3DC, group::FIELD_FILL),
    pin(&data::component::function::TRANSFORM_RELATIVE_TO, group::FIELD_FILL),
    pin(&data::region_manager::proposed::pin::RUN_PARK, group::FIELD_STORES),
    pin(&data::region_manager::proposed::function::RUN_PASS, group::FIELD_STORES),
    pin(&data::region_manager::proposed::pin::RUN_PASS_ENTRY_LOOP_BLOCK, group::FIELD_STORES),
    pin(&data::field::proposed::pin::REMOVE_OBJECT, group::FIELD_STORES),
    pin(&data::region_store::proposed::function::CONSTRUCT, group::FIELD_STORES),
    pin(&data::region_store::proposed::function::UNLOAD, group::FIELD_STORES),
    pin(&data::region_store::proposed::function::RETURN_RECORD, group::FIELD_STORES),
    pin(&data::region_entry::proposed::function::REMOVE_FIELD, group::FIELD_STORES),
    pin(&data::region_store::proposed::function::EXCLUDE_CELLS, group::FIELD_STORES),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_EXCLUDE_BLOCK, group::FIELD_STORES),
    pin(&data::region_manager::proposed::function::REMOVE_FIELDS, group::FIELD_STORES),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_ACTIVE_PUSH_BLOCK, group::FIELD_STORES),
    pin(&data::std::proposed::function::VECTOR_INSERT, group::FIELD_STORES),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_ZONE_SECTOR_BLOCK, group::REGION_SIM),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_ZONE_REMOVED_BLOCK, group::REGION_SIM),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_ZONE_REMOVED_SKIP, group::REGION_SIM),
    pin(&data::effect_field::proposed::pin::MOVE_NEAR_BLOCK, group::EFFECT_VIEWS),
    pin(&data::region::proposed::function::GENERATE_ENTRY, group::FIELD_SCAN),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_SCAN_FIELD_LOAD_BLOCK, group::FIELD_SCAN),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_SCAN_SETUP_BLOCK, group::FIELD_SCAN),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_SCAN_LOOP_BLOCK, group::FIELD_SCAN),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_SCAN_TAIL_BLOCK, group::FIELD_SCAN),
    pin(&data::region::proposed::function::GET_DENSITY, group::FIELD_SCAN),
    pin(&data::boundary::proposed::pin::FALLOFF_CONTAINS, group::FIELD_SCAN),
    pin(&data::spline_tube_boundary::proposed::function::CONTAINS, group::FIELD_SCAN),
    pin(&data::boundary_list::proposed::pin::POINT_INCLUDED_NOT_EXCLUDED, group::FIELD_SCAN),
    pin(&data::boundary::proposed::pin::CONTAINS, group::FIELD_SCAN),
    pin(&data::cylinder_boundary::proposed::pin::CAPSULE_SHAPE_TEST, group::FIELD_SCAN),
    pin(&data::sphere_boundary::proposed::pin::SHAPE_TEST, group::FIELD_SCAN),
    pin(&data::box_boundary::proposed::function::SHAPE_TEST, group::FIELD_SCAN),
    pin(&data::random::proposed::pin::FLOAT_RANGE_WHOLE, group::FIELD_SCAN),
    pin(&data::field::proposed::pin::RESOURCE_OBJECT_FIELD_GET_OFFSET, group::FIELD_SCAN),
    pin(&data::field::proposed::pin::GET_OFFSET, group::FIELD_SCAN),
    pin(&data::field::proposed::pin::VOLUMETRIC_FOG_FIELD_GET_OFFSET, group::FIELD_SCAN),
    pin(&data::field::proposed::pin::VOLUMETRIC_CLOUD_FIELD_GET_OFFSET, group::FIELD_SCAN),
    pin(&data::lib::proposed::pin::RETURN_TRUE, group::FIELD_SCAN),
    pin(&data::lib::proposed::pin::RETURN_FALSE, group::FIELD_SCAN),
    pin(&data::region::proposed::pin::GENERATE_ENTRY_QUIET_WALK_BLOCK, group::QUIET_CELLS),
    pin(&data::region::proposed::pin::GET_BOUNDS, group::QUIET_CELLS),
    pin(&data::field::proposed::function::RESOURCE_OBJECT_FIELD_YIELD, group::FIELD_FILL),
    pin(&data::region_store::proposed::pin::AREA_ACTIVATE_HEAD_BLOCK, group::FIELD_FILL),
    pin(&data::region_store::proposed::pin::AREA_ACTIVATE_TAIL_BLOCK, group::FIELD_FILL),
    pin(&data::field::proposed::function::RESOURCE_OBJECT_FIELD_AREA_ACTIVATE, group::FIELD_FILL),
    pin(&data::random::proposed::pin::FLOAT_RANGE_WHOLE, group::FIELD_FILL),
    pin(&data::mass_traffic::proposed::pin::UPDATE_OBJECT_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::function::MEMBER_GET_PLACE, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B4880_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B5B20_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B79A0_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::function::BUILD_LANES_8B9520, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B09C0_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::JOB_DISTANCE_8A22B0_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B02F0_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B38B0_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::NETWORK_8BD540_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::SHIP_LANE_8BF570_TRANSFORM_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8AFF80_FILTER_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B38B0_MAP_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::BUILD_LANES_8B4140_FILTER_BLOCK, group::POLICY),
    pin(&data::mass_traffic::proposed::function::WAYPOINT_TREE_ALLOC, group::POLICY),
    pin(&data::mass_traffic::proposed::function::WAYPOINT_TREE_CONSTRUCT, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::RBTREE_REBALANCE, group::POLICY),
    pin(&data::mass_traffic::proposed::function::WAYPOINT_TREE_EMPLACE, group::POLICY),
    pin(&data::mass_traffic::proposed::pin::REPAIR_BOX_BLOCK, group::POLICY),
    pin(&data::sector::proposed::pin::FREE_PLACE_INTO_ZONE_BLOCK, group::POLICY),
    pin(&data::sector::proposed::pin::FREE_PLACE_OUT_OF_ZONE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::FREE_PLACE_RESERVED_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::RESERVED_PLACE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::SIGHT_FROM_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::SIGHT_TO_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::SURFACE_OF_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::SURFACE_TOWARDS_A_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::SURFACE_TOWARDS_B_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_PLACE_INTO_SECTOR_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_PLACE_INTO_ZONE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_GOAL_IN_ZONE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_SHIP_IN_ZONE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_SHIP_FROM_GOAL_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_THING_ON_WAY_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_AHEAD_A_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_TO_AHEAD_B_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_DOCKING_PLACE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_APPROACH_A_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::MOVE_APPROACH_B_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::DOCKING_APPROACH_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::PARKING_A_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::PARKING_B_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::PARKING_C_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::PARKING_D_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::ATTACH_PLACE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::DETACH_PLACE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::QUADRANT_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::AREA_OBSTRUCTED_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::BUILD_PLACE_FREE_BLOCK, group::POLICY),
    pin(&data::script_action::proposed::pin::TRAFFIC_PLACE_BLOCK, group::POLICY),
    pin(&data::zone::proposed::pin::DROP_PLACE_ONE_THING_BLOCK, group::POLICY),
    pin(&data::zone::proposed::pin::DROP_PLACE_EACH_THING_BLOCK, group::POLICY),
]);

/// Names used by the status row. Read-only after initialization.
#[rustfmt::skip]
pub static GROUP_NAMES: Cell<[CText; 26]> = Cell::new([
    CText::of(c"region"),
    CText::of(c"fields"),
    CText::of(c"traffic"),
    CText::of(c"effects"),
    CText::of(c"effect_rows"),
    CText::of(c"highway"),
    CText::of(c"scenes"),
    CText::of(c"context"),
    CText::of(c"policy"),
    CText::of(c"shape_refresh"),
    CText::of(c"mining"),
    CText::of(c"xs_detail"),
    CText::of(c"camera_probe"),
    CText::of(c"highway_rows"),
    CText::of(c"highway_speed"),
    CText::of(c"sound_rng"),
    CText::of(c"view_scenes"),
    CText::of(c"field_fill"),
    CText::of(c"traffic_views"),
    CText::of(c"traffic_rows"),
    CText::of(c"traffic_pass"),
    CText::of(c"field_stores"),
    CText::of(c"region_sim"),
    CText::of(c"effect_views"),
    CText::of(c"field_scan"),
    CText::of(c"quiet_cells"),
]);

/// Field inventory in the order of RC_FA_TABLE. The C tests index this same array by name.
pub static FIELD_ADDRESSES: Cell<[FieldAddress; 74]> = Cell::new([
    field(
        c"MANAGER",
        data::region_manager::global::INSTANCE.rva,
        c"U::Regions::RegionManager *: its store +0x60 (active list +0xa0..+0xb0, lock +0xc8), Run's state",
    ),
    field(
        c"RADII",
        data::region::global::RADIUS_ROWS.rva,
        c"{begin, end} of the region radius rows (5 floats: value, -, -, radius, chunk)",
    ),
    field(
        c"VIEW_INDEX",
        data::component::global::VIEW_CACHE_INDEX.rva,
        c"g_ComponentViewCacheIndex (the published bank)",
    ),
    field(
        c"VIEW_INDEX_ALT",
        data::component::global::VIEW_CACHE_LATEST_INDEX.rva,
        c"g_ComponentViewCacheIndexAlt (the bank of a thread with TLS+0x314 set)",
    ),
    field(
        c"REGION_PASS",
        data::region_manager::proposed::function::RUN_PASS.rva,
        c"the region pass over one store (RegionManager::Run's)",
    ),
    field(
        c"RSIM_SECTOR_SITE",
        data::region_manager::proposed::site::RUN_PASS_CACHED_SECTOR_SITE.rva,
        c"0xeea8a0: call 0xcd350(the camera's bank parent, &sector, 1)",
    ),
    field(
        c"CACHED_SECTOR",
        data::component::proposed::function::GET_CACHED_SECTOR.rva,
        c"the cached class-0x58 ancestor, referenced (through 0x3d91e0)",
    ),
    field(
        c"RSIM_CLUSTER_SITE",
        data::region_manager::proposed::site::RUN_PASS_CACHED_CLUSTER_SITE.rva,
        c"0xeea8a0: call 0x490040(sector, &cluster, 0)",
    ),
    field(
        c"CACHED_CLUSTER",
        data::component::proposed::function::GET_CACHED_CLUSTER.rva,
        c"the cached class-0xf ancestor, referenced",
    ),
    field(
        c"RSIM_POSITION_SITE",
        data::region_manager::proposed::site::RUN_PASS_CACHED_POSITION_SITE.rva,
        c"0xeea8a0: call 0x9fcc10(-, &position, cluster)",
    ),
    field(
        c"CACHED_POSITION",
        data::camera::proposed::function::GET_CACHED_POSITION.rva,
        c"the camera's cached position in a cluster",
    ),
    field(
        c"CACHED_PARENTS",
        data::component::proposed::function::FIND_CACHED_ANCESTOR.rva,
        c"the cached ancestor walk (object +0xe0 + bank * 0x80)",
    ),
    field(
        c"EFFECT_FIELD_MOVE",
        data::effect_field::proposed::function::MOVE.rva,
        c"U::Regions::EffectField::vfunc10 (Region::Move)",
    ),
    field(
        c"EFFECT_DISTANCE_SITE",
        data::effect_field::proposed::site::MOVE_DISTANCE_SITE.rva,
        c"0xee07c0: call 0x3e0e70(player, &point, region, 1, -, 0.0)",
    ),
    field(
        c"CACHED_DISTANCE",
        data::component::proposed::function::CACHED_DISTANCE_SQ_TO.rva,
        c"GetCachedDistanceSqTo",
    ),
    field(
        c"EFFECT_NEAR_BLOCK",
        data::effect_field::proposed::pin::MOVE_NEAR_BLOCK.rva,
        c"0xee07c0's near branch with rbx = the sector: 0x3dde10(-, -, rbx), FindZoneAt(rbx), CreateTempZone(rbx); rbx reloaded at 0xee0d59 (pinned, 0x320)",
    ),
    field(
        c"GENERATE",
        data::region::proposed::function::GENERATE_ENTRY.rva,
        c"an entry's generation (0xeea8a0 per entry)",
    ),
    field(
        c"QUIET_WALK",
        data::region::proposed::pin::GENERATE_ENTRY_QUIET_WALK_BLOCK.rva,
        c"0xee7290 from its work list's reset through its walk of the cluster's regions to the test of the list (pinned, 0x547)",
    ),
    field(
        c"QUIET_BOUNDS",
        data::region::proposed::pin::GET_BOUNDS.rva,
        c"a region's slot 0x1498: its bounds (half sizes, centre at +0x10) or the shared empty ones (pinned, 0x1b)",
    ),
    field(
        c"QUIET_TRANSFORM",
        data::component::proposed::function::GET_WORLD_TRANSFORM.rva,
        c"the transform of an object from its published cache: (object, &out, NULL, 0)",
    ),
    field(
        c"QUIET_LIST_LOCK",
        data::region::global::FIELD_LISTS_LOCK.rva,
        c"the lock of the regions' field lists (+0x288)",
    ),
    field(
        c"ZONE_SECTOR_BLOCK",
        data::region::proposed::pin::GENERATE_ENTRY_ZONE_SECTOR_BLOCK.rva,
        c"0xee7290 from the entry's zone load (+0x8e0) to the sector test's end (pinned, 0x220)",
    ),
    field(
        c"ZONE_SECTOR_SITE",
        data::region::proposed::site::GENERATE_ENTRY_ZONE_SECTOR_SITE.rva,
        c"0xee7290: test [rax+rsi+0x11c], 0x10000 (the cell zone's published cache)",
    ),
    field(
        c"ZONE_SECTOR_WALK",
        data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_WALK,
        c"0xee7290: its cached parents walk to the class-0x58 ancestor",
    ),
    field(
        c"ZONE_SECTOR_FOUND",
        data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_FOUND,
        c"0xee7290: the walk found a sector (rbx)",
    ),
    field(
        c"ZONE_SECTOR_NONE",
        data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_NONE,
        c"0xee7290: the walk found none",
    ),
    field(
        c"ZONE_SECTOR_UNTESTED",
        data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_UNTESTED,
        c"0xee7290: no zone, or its cache not published: the entry kept untested",
    ),
    field(
        c"ZONE_REMOVED_BLOCK",
        data::region::proposed::pin::GENERATE_ENTRY_ZONE_REMOVED_BLOCK.rva,
        c"0xee7290 from the holder cluster's load to the removed test's end (pinned, 0x2d0)",
    ),
    field(
        c"ZONE_REMOVED_SITE",
        data::region::proposed::site::GENERATE_ENTRY_ZONE_REMOVED_SITE.rva,
        c"0xee7290: test [rcx+rax+0x11c], 0x40000 (a tested zone removed in its published cache)",
    ),
    field(
        c"ZONE_REMOVED_KEEP",
        data::region::proposed::GENERATE_ENTRY_ZONE_REMOVED_KEEP,
        c"0xee7290: the entry's generation goes on",
    ),
    field(
        c"ZONE_REMOVED_SKIP",
        data::region::proposed::pin::GENERATE_ENTRY_ZONE_REMOVED_SKIP.rva,
        c"0xee7290: the entry left without generation (pinned, 0x30)",
    ),
    field(
        c"ACTIVE_PUSH",
        data::region::proposed::pin::GENERATE_ENTRY_ACTIVE_PUSH_BLOCK.rva,
        c"0xee7290: an entry that got its zone onto the manager's active list (pinned, 0x60)",
    ),
    field(
        c"VECTOR_INSERT",
        data::std::proposed::function::VECTOR_INSERT.rva,
        c"a std::vector<void *> insert at a position (the growth X4's push calls)",
    ),
    field(
        c"FIELD_MOVE",
        data::field::proposed::function::MOVE.rva,
        c"U::Regions::Field::vfunc10 (Region::Move)",
    ),
    field(
        c"FV_OFFSET_SITE",
        data::field::proposed::site::MOVE_CAMERA_OFFSET_SITE.rva,
        c"0xedc540: call Camera::GetOffset 0x97a300(camera, &offset, time, zone)",
    ),
    field(
        c"CAMERA_OFFSET",
        data::camera::proposed::function::GET_OFFSET_97A300.rva,
        c"Camera::GetOffset",
    ),
    field(
        c"FV_GTR_SITE",
        data::field::site::MOVE_TRANSFORM_SITE.rva,
        c"0xedc540: call 0x3db8a0(object, &out, time, zone, 0), the stub takes the field (mov r8, rsi)",
    ),
    field(
        c"GTR",
        data::component::function::TRANSFORM_RELATIVE_TO.rva,
        c"U::Component::GetTransformRelativeTo",
    ),
    field(
        c"FV_FACTOR",
        data::field::global::KEEP_RADIUS_FACTOR.rva,
        c"the 1.0201 Field::vfunc10 multiplies the radius' square by",
    ),
    field(
        c"FS_RUN_BLOCK",
        data::region_manager::proposed::RUN_PASS_BLOCK,
        c"RegionManager::Run's pass block (pinned, 0x152)",
    ),
    field(
        c"FS_RUN_SITE",
        data::region_manager::proposed::site::RUN_PASS_CALL_SITE.rva,
        c"RegionManager::Run: call 0xeea8a0(manager+0x60)",
    ),
    field(
        c"FS_REMOVED_SITE",
        data::region_manager::proposed::site::RUN_REMOVED_FIELDS_SITE.rva,
        c"RegionManager::Run: call 0xef2e90(manager), the removed fields",
    ),
    field(
        c"REMOVED_FIELDS",
        data::region_manager::proposed::function::REMOVE_FIELDS.rva,
        c"the removed fields' pass",
    ),
    field(
        c"FS_GENERATE_SITE",
        data::region_manager::proposed::site::RUN_PASS_GENERATE_SITE.rva,
        c"0xeea8a0: call 0xee7290(entry, &centre, &list, sector, &regions, size, flag)",
    ),
    field(
        c"FS_GENERATE_LOOP",
        data::region_manager::proposed::pin::RUN_PASS_ENTRY_LOOP_BLOCK.rva,
        c"0xeea8a0's entry loop (pinned, 0xc0)",
    ),
    field(
        c"FS_EXCLUDE_SITE",
        data::region::proposed::site::GENERATE_ENTRY_EXCLUDE_SITE.rva,
        c"0xee7290: call 0xeed4c0(store, a, b, c, size, &position, d), a big object's exclusion",
    ),
    field(
        c"FS_EXCLUDE_CALLER",
        data::region::proposed::pin::GENERATE_ENTRY_EXCLUDE_BLOCK.rva,
        c"0xee7290 around that call (pinned, 0x80)",
    ),
    field(
        c"EXCLUDE",
        data::region_store::proposed::function::EXCLUDE_CELLS.rva,
        c"the exclusion of the smaller levels' cells",
    ),
    field(
        c"FS_RETURN_SITE",
        data::field::proposed::site::REMOVE_OBJECT_RETURN_RECORD_SITE.rva,
        c"0xedc9a0: call 0xeed700(store, field, object, cluster)",
    ),
    field(
        c"FIELD_REMOVE_OBJECT",
        data::field::proposed::function::REMOVE_OBJECT_EDC9A0.rva,
        c"a field's object removal",
    ),
    field(
        c"RETURN_RECORD",
        data::region_store::proposed::function::RETURN_RECORD.rva,
        c"an object's record back into the store cell holding it",
    ),
    field(
        c"STORE_NEW",
        data::region_store::proposed::function::CONSTRUCT.rva,
        c"a store's construction (0x90 bytes)",
    ),
    field(
        c"STORE_UNLOAD",
        data::region_store::proposed::function::UNLOAD.rva,
        c"a store's unload: its entries reset, then its active list (+0x40) emptied",
    ),
    field(
        c"ENTRY_FIELD_OUT",
        data::region_entry::proposed::function::REMOVE_FIELD.rva,
        c"an entry's removal of one field",
    ),
    field(
        c"SCAN_SETUP",
        data::region::proposed::pin::GENERATE_ENTRY_SCAN_SETUP_BLOCK.rva,
        c"0xee7290: the cell's centre and half extents into the candidate loop's registers and frame (pinned, 0xa1)",
    ),
    field(
        c"SCAN_LOOP",
        data::region::proposed::pin::GENERATE_ENTRY_SCAN_LOOP_BLOCK.rva,
        c"0xee7290's candidate loop from its counter's reset through the density test (pinned, 0x1be)",
    ),
    field(
        c"SCAN_SITE",
        data::region::proposed::site::GENERATE_ENTRY_DENSITY_SITE.rva,
        c"0xee7290: call 0x768f40(region, &position), the stub takes the frame and the field (mov r8, rsp; mov r9, r13)",
    ),
    field(
        c"SCAN_TAIL",
        data::region::proposed::pin::GENERATE_ENTRY_SCAN_TAIL_BLOCK.rva,
        c"0xee7290: the loop's tail (the counter's step, the registers' reload, the chain state; pinned, 0x36)",
    ),
    field(
        c"SCAN_FIELD_LOAD",
        data::region::proposed::pin::GENERATE_ENTRY_SCAN_FIELD_LOAD_BLOCK.rva,
        c"0xee7290: the draws' range 2.0 into xmm12, the field from [rbp-0x20] into r13 (pinned, 0xd)",
    ),
    field(
        c"REGION_DENSITY",
        data::region::proposed::function::GET_DENSITY.rva,
        c"a region's density at a position: 1 without boundaries, 0 outside them, else the falloff",
    ),
    field(
        c"FALLOFF_CONTAINS",
        data::boundary::proposed::function::FALLOFF_CONTAINS_96E910.rva,
        c"the boundaries' containment: in an excluding one 0, in an including one 1, else 0",
    ),
    field(
        c"TUBE_CONTAINS",
        data::spline_tube_boundary::proposed::function::CONTAINS.rva,
        c"SplineTubeBoundary slot 6: the box around its spline (+0x128), inside it its group of capsules (+0x70)",
    ),
    field(
        c"GROUP_TEST",
        data::boundary_list::proposed::function::POINT_INCLUDED_NOT_EXCLUDED_96E800.rva,
        c"a tube's group of capsules, slot 1: in an excluding shape 0, in an including one 1, else 0 (pinned, 0x103)",
    ),
    field(
        c"SHAPE_CONTAINS",
        data::boundary::proposed::pin::CONTAINS.rva,
        c"slot 6 of the cylinder, sphere and box boundaries: the shape at +8, its slot 1",
    ),
    field(
        c"CAPSULE_TEST",
        data::cylinder_boundary::proposed::pin::CAPSULE_SHAPE_TEST.rva,
        c"a capsule shape's slot 1: a +8, b +0x18, radius +0x28",
    ),
    field(
        c"SPHERE_TEST",
        data::sphere_boundary::proposed::pin::SHAPE_TEST.rva,
        c"a sphere shape's slot 1: centre +8, radius +0x18",
    ),
    field(
        c"BOX_TEST",
        data::box_boundary::proposed::function::SHAPE_TEST.rva,
        c"a box shape's slot 1",
    ),
    field(
        c"RNG_FLOAT",
        data::random::function::FLOAT_RANGE.rva,
        c"Random::FloatState(&state, range): one step of the state, (float)(u32)state * 2^-32 * range",
    ),
    field(
        c"FIELD_OFFSET_OWN",
        data::field::proposed::pin::RESOURCE_OBJECT_FIELD_GET_OFFSET.rva,
        c"a field's slot 20 (its offset): the object fields' own (+0x1170)",
    ),
    field(
        c"FIELD_OFFSET_NONE",
        data::field::proposed::pin::GET_OFFSET.rva,
        c"a field's slot 20: the shared zero offset",
    ),
    field(
        c"FIELD_OFFSET_FOG",
        data::field::proposed::pin::VOLUMETRIC_FOG_FIELD_GET_OFFSET.rva,
        c"a field's slot 20: the volumetric fog field's own (+0x1190)",
    ),
    field(
        c"FIELD_OFFSET_CLOUD",
        data::field::proposed::pin::VOLUMETRIC_CLOUD_FIELD_GET_OFFSET.rva,
        c"a field's slot 20: the volumetric cloud field's own (+0x11a0)",
    ),
    field(
        c"FIELD_TRUE",
        data::stub::rva::RETURN_TRUE,
        c"a field's slot 27 (candidates near an arrival left out): yes",
    ),
    field(
        c"FIELD_FALSE",
        data::lib::proposed::pin::RETURN_FALSE.rva,
        c"a field's slot 27: no",
    ),
]);

/// X4MP_LOAD_TRAFFIC_ONCE: the exit condition of X4's mass-traffic switch-on pass (a policy pin).
pub mod traffic_once {
    use x4::data::mass_traffic::proposed::function::SWITCH_ON_PASS;

    /// Offset of the exit condition (a JE) inside the switch-on pass; both pinned builds hold the same bytes.
    const EXIT: u32 = 0x31a;
    /// The word's 9.00 RVA (C's RC_LT_SITE).
    pub const SITE: u32 = SWITCH_ON_PASS.rva + EXIT;
    /// X4's own word there: JE to the pass's exit.
    pub const CONDITIONAL: [u8; 2] = [0x74, 0x50];
    /// Ours from the load request to the first join: JMP to the same exit, so each network gets one attempt.
    pub const ONCE: [u8; 2] = [0xeb, 0x50];
}
