//! The C-visible camera entries and the imports for shared C state, test overrides and neighbouring modules.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use crate::win_ffi::{c_long, c_ulong};
use x4::Address;
use x4::CText;
use x4::c::*;

use x4::call::IsClassByte;
use x4::data::component;

use super::checks::{ownership_check, patches_restore};
use super::fill::field_fill_calls::FillCalls;
use super::fill::{field_objects_apply, resource_areas_compute, tree_nodes_find, view_points_get};
use super::frame::{cameras_update, groups_arm, join_install};
use super::highway::highway_frames_apply::PoseBuffer;
use super::highway::{highway_rows_log, pick_rows_show};
pub use super::install::groups_patch::{install_group, remove_patches};
use super::install::jump_thunks_write as jumps;
use super::install::stubs_check;
pub use super::install::stubs_check::stubs_owned;
pub use super::install::unwind_register::unwind;
use super::install::{pages_allocate, stubs_write};
use super::lua_export;
use super::near::{camera_probes_count, xs_details_resolve};
use super::pick_rows_log::Extra;
use super::poses_latch::{PoseCopy, PoseEntry};
use super::region_ancestors_resolve::Which;
use super::region_position_get::Position;
use super::shape::shape_interval_compute::BoundsBuffer;
use super::shape::{
    shape_interval_compute, shape_keys_find, shape_points_latch, sound_words_set, thread_class_get,
};
use super::site_tables::{CallSite, FieldAddress, JumpSite, LoadSite, Pin};
pub use super::sites::distance_hold::{effect_hold, give_back_effects, own_distance};
pub use super::sites::forms_read::{call_state, jump_state, site_state};
pub use super::sites::page_slots::{page_slots, page_slots_ok};
pub use super::sites::pins_check::pins_ok;
use super::sites::{forms_read, page_slots as page, pins_check};
use super::standin_answers_get::SceneAnswer;
use super::standins_locate::{MANAGERS, PAIRS, SHADOWS};
pub use super::standins_locate::{k_cameras, k_manager, k_shadow};
use super::state::{
    ActivateFn, BayPlaceFn, BoundsFn, CollectFn, EffectFn, GetOffsetFn, GtrFn, HwSetFn, LaneCameraFn,
    MtRbtreeRebalanceFn, MtWpAllocFn, MtWpConstructFn, MtWpEmplaceFn, MtWpFilterFn, PARTS, PICK_RING,
    PoseAtFn, ProbeDistanceFn, ProbeOffsetFn, ProbeVectorFn, ProbeWalkFn, RC_CALLS, RC_JUMPS, RC_PICK_ROWS,
    RC_PLACE_KINDS, RC_PROBE_SITES, RC_SITES, RandFn, RsimAncestorFn, RsimDistanceFn, RsimPositionFn,
    SHAPE_KEY_TABLE, STATE, TradePlaceFn, TrafficRelFn, XsDistanceFn, XsExternalFn, XsPlayerFn, XsTargetFn,
    ZoneTestFn,
};
use super::status;
use super::stores::cell_generations_filter::Generation;
use super::stores::store_calls_apply::Exclusion;
use super::stores::store_cells_count::FsCell;
use super::stores::{
    cell_generations_filter, field_stores_find, record_returns_resolve, region_readers_apply,
    store_calls_apply, store_cells_count, store_passes_apply,
};
use super::traffic_keep;
use super::types;
use super::types::{
    AREA_ACTIVATE_CALL, AREA_OBJ_PROB_CALL, AREA_OBJ_PROB_DOMAIN, AREA_OBJ_YIELD_DOMAIN, AREA_REC_PROB_CALL,
    AREA_REC_PROB_DOMAIN, AREA_REC_YIELD_DOMAIN, BANK, CAMERA_IN_MANAGER, CAMERA_IN_UNIVERSE, CAMERA_SIZE,
    CAMERAS, EFFECT_CAMERA_CALL, EFFECT_ROWS, FILL_AREA_CALL, FILL_AREA_DOMAIN, FILL_DOMAIN, FILL_ENTRIES,
    FILL_REFRESH_CALL, FILL_YIELD_CALL, FILL_YIELD_DOMAIN, FS_CELLS, FS_EXCLUDE_CALL, FS_GENERATE_CALL,
    FS_REMOVED_CALL, FS_RETURN_CALL, FS_RUN_CALL, FS_STORE_BYTES, FV_FAR, FV_GTR_CALL, FV_OFFSET_CALL,
    HWROW_CALL, HWROW_RING, MANAGER, MANAGER2, MtEmplaceResult, PLAYER_IN_UNIVERSE, POSE_DEPTH, PROBE_CALL,
    PROBE_SITES, RSIM_CLUSTER_CALL, RSIM_EFFECT_CALL, RSIM_POSITION_CALL, RSIM_SECTOR_CALL, SHADOW,
    SHAPE_INTERVAL_CALL, SHAPE_KEYS, SHAPE_RNG_DOMAIN, SHAPE_UPDATE_CALL, SITES, SOUND_CALL, STANDINS,
    THUNK_SIZE, XS_DISTANCE_CALL, XS_EXTERNAL_CALL, XS_TARGET_CALL, YieldCtx, call, group, object, row_group,
    slot,
};
use super::views::{effect_views_resolve, field_fill_apply, field_views_filter};
use super::x4_needs::{CALL_SITES, FIELD_ADDRESSES, GROUP_NAMES, JUMP_SITES, LOADS, PINS, traffic_once};
use super::{
    ancestors_find, controllable_resolve, effect_camera_resolve, effect_rows_log, load_traffic,
    mining_near_resolve, object_standin_resolve, passes_check, pick_rows_log, policy_thunks_write,
    poses_latch, region_ancestors_resolve, region_position_get, repair_box_resolve, script_place_resolve,
    slots_locate, stand_ins_resolve, standin_answers_get, standin_camera_write, trade_place_resolve,
    traffic_activation_log, traffic_camera_resolve, transform_compute, transform_get, world_watch,
    zone_tests_filter,
};

/// The aligned keys' table length by its C name (an array length).
const RC_SHAPE_KEYS: usize = SHAPE_KEYS;

/// The effect rows' ring length by its C name (an array length).
const RC_EFFECT_ROW_RING: usize = EFFECT_ROWS;
/// The last player slot (players 1..8; C's PILOT_SLOTS).
pub const PILOT_LAST_SLOT: u32 = 8;
/// world_identity_key's class for "no key" (C's WORLD_KEY_NONE).
pub const WORLD_KEY_NONE: u32 = 2;

/// An effect deferral row (C's rc_effect_row_t), as the ring keeps it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct EffectRow {
    /// The tick the effect was created in.
    pub tick: u64,
    /// The owner's world identity key.
    pub key: u64,
    /// The shot time (a double's bits).
    pub time: u64,
    /// The thread's game time (a double's bits).
    pub now: u64,
    /// The thread's random word.
    pub word: u64,
    /// The element's delay (a float's bits).
    pub delay: u32,
    /// The effect shows later than now.
    pub deferred: u8,
    /// The owner's key class.
    pub klass: u8,
    /// A read failed.
    pub unreadable: u8,
}

impl EffectRow {
    /// An empty row (C's zeroed ring).
    pub const ZERO: EffectRow = EffectRow {
        tick: 0,
        key: 0,
        time: 0,
        now: 0,
        word: 0,
        delay: 0,
        deferred: 0,
        klass: 0,
        unreadable: 0,
    };
}

/// View points, one stand-in each (view_points' VIEW_MAX: C's array length).
const VIEW_MAX: usize = STANDINS;

/// A policy row (C's rc_pick_row_t), as C's ring keeps it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PickRow {
    /// The tick the row was written in.
    pub tick: u64,
    /// The object's world identity key (0 without a runtime ID).
    pub key: u64,
    /// The object's runtime ID (its zone's for a mass traffic object).
    pub runtime: u64,
    /// Which decision (a site number, 0x101..).
    pub site: u32,
    /// The first counter.
    pub a: u32,
    /// The second counter.
    pub b: u32,
    /// The third counter.
    pub pend: u32,
    /// The stand-in chosen.
    pub two: u8,
    /// Who decided: 1 the MoveWorker, 2 the frame thread, 3 another thread.
    pub mover: u8,
    /// The row has a position.
    pub has_pos: u8,
    /// The row has the counters.
    pub has_ab: u8,
    /// The position.
    pub pos: [f32; 3],
}

/// A page slot as C's `void *volatile *`.
fn slot_c(slot: Address) -> *mut Volatile<*mut c_void> {
    slot.as_c().cast()
}

/// Traffic pass text in the caller's bounded status subrow.
pub fn traffic_pass(out: &mut [u8]) {
    traffic_pass_c(out.as_mut_ptr().cast(), out.len());
}

/// Scene text in the caller's bounded status subrow.
pub fn scenes(out: &mut [u8]) {
    scenes_c(out.as_mut_ptr().cast(), out.len());
}

/// The load's object register, or none when it does not use a policy thunk.
pub fn site_object(i: u32) -> u32 {
    u32::from(LOADS.at(i as usize).object)
}

/// Where that load is in X4.
pub fn site_rva(i: u32) -> u32 {
    LOADS.at(i as usize).rva
}

/// Shadow slot selected by one RIP-relative load.
pub fn site_slot(i: u32) -> u32 {
    u32::from(LOADS.at(i as usize).slot)
}

/// One of the three instruction bytes before the load's displacement.
pub fn site_prefix(i: u32, n: u32) -> u8 {
    LOADS.at(i as usize).prefix[n as usize]
}

/// Group that arms the indexed load.
pub fn site_group(i: u32) -> u32 {
    u32::from(LOADS.at(i as usize).group)
}

/// Group that arms the indexed direct call.
pub fn call_group(i: u32) -> u32 {
    u32::from(CALL_SITES.at(i as usize).group)
}

/// Group that arms the indexed jump.
pub fn jump_group(i: u32) -> u32 {
    u32::from(JUMP_SITES.at(i as usize).group)
}

/// The original effect creation call passes four objects and eight words unchanged.
type CreateEffect =
    extern "C" fn(Opaque, Opaque, Opaque, Opaque, u64, u64, u64, u64, u64, u64, u64, u64) -> Opaque;

/// Address used by the policy thunks for the exported pick hook.
pub fn pick_entry() -> Address {
    Address::new(c_functions::rc_pick as *const () as usize)
}

/// Clear the complete, already allocated stand-in page before installation.
pub fn clear_page() {
    x4::mem::own_zero(page().as_c(), 0, types::PAGE_SIZE);
}

/// The identity rows in the running build used for the effect camera.
pub fn effect_posrot_rows() -> Address {
    x4::image::address(x4::data::pos_rot::proposed::global::IDENTITY_POSROT_ROWS.rva)
}

/// Address of the original direct callee in the running image.
pub fn call_target(call: u32) -> Address {
    Address::new(x4::image::p(CALL_SITES.at(call as usize).target) as usize)
}

/// Name under which the status row reports this group.
pub fn group_name(i: u32) -> CText {
    GROUP_NAMES.at(i as usize)
}

/// Publish the failing stage before incrementing the interlocked count.
pub fn fail(reason: CText) -> i32 {
    set_stage(reason);
    count_failure();
    0
}

/// The core measures from the end of a 9.00 instruction in the active build.
pub fn displacement(at: u32, length: u32, to: Address) -> i32 {
    x4::patch::disp_to(at, length, to.value() as *const u8)
}

/// Let the highway players module restore its own instructions in the same pin scratch buffer.
pub fn restore_highway(rva: u32, copy: &mut [u8]) {
    restore_highway_c(rva, copy.as_mut_ptr(), copy.len() as u32);
}

/// Use the gate's aligned block operation, including rollback when the second block fails.
pub fn compare_code<const N: usize>(at: u32, expected: &[u8; N], value: &[u8; N]) -> bool {
    view_cas_bytes(at, expected.as_ptr(), value.as_ptr(), N as u32) != 0
}

/// No stub means no write to the caller's seven-byte buffer.
fn write_form(out: *mut u8, form: Option<[u8; 7]>) -> i32 {
    let Some(bytes) = form else {
        return 0;
    };
    Address::new(out as usize).store_plain(bytes);
    1
}

/// The base used by the gate's unwind registration.
pub fn image_base() -> Address {
    Address::new(x4::image::base() as usize)
}

/// Check the full displacement before truncation to the field written at the site.
pub fn in_reach(rva: u32, length: u32, target: Address) -> bool {
    x4::patch::disp_fits(rva, length, target.value() as *const u8)
}

/// Release a rejected candidate through the same allocation counters as the C gate.
pub fn release_page(page: Address) {
    x4::os::release(page.as_c());
}

/// Copy the test table before crossing any other call boundary.
pub fn test_fill_calls() -> Option<FillCalls> {
    x4::c::refer(STATE.fill_test.get()).copied()
}

/// Borrow the shared stub page for byte comparisons.
pub fn stub_page() -> Option<x4::patch::CodePage<{ types::STUB_SIZE }>> {
    x4::patch::CodePage::from_c(stubs().value() as *mut u8)
}

/// Rebuild a policy thunk for the live ownership check.
pub fn policy_bytes(i: u32, out: &mut [u8; THUNK_SIZE]) -> usize {
    policy_thunks_write::thunk_bytes(i, Address::new(out.as_mut_ptr() as usize)) as usize
}

/// Build the ownership copy with the same live-page branch destinations as the installed jump.
pub fn jump_bytes(i: u32, out: &mut [u8; types::JUMP_STRIDE as usize], resume: Address) -> usize {
    jumps::write(i, Address::new(out.as_mut_ptr() as usize), resume) as usize
}

/// The mining test invoked with the cluster, position and frame from the interrupted function.
pub fn mining_entry() -> Address {
    Address::new(c_functions::rc_mining_near as *const () as usize)
}

/// The seed hook shared by the speed multiplier, wobble and bump paths.
pub fn seed_entry() -> Address {
    Address::new(c_functions::rc_hw_speed_seed as *const () as usize)
}

/// The live sector lookup called with the zone in rsi.
pub fn sector_entry() -> Address {
    Address::new(c_functions::rc_rsim_zone_sector as *const () as usize)
}

/// The generation test called with the zone in rax.
pub fn kept_entry() -> Address {
    Address::new(c_functions::rc_rsim_zone_kept as *const () as usize)
}

// Effect distance takes two stack arguments, then a pointer to the saved sector in rbx.
// The core supplies the SEH frame and restores the possibly changed sector before returning.
x4::rbx_entry!(rc_ev_entry, c_functions::rc_ev_distance, 2);
// X4's own function for the active camera writes rax alone, and the highway's scene counts on it: it holds the player's
// camera in rcx across the call and compares the answer with it.
x4::keeping_entry!(rc_active8_entry, c_functions::rc_scene_active8);

/// Select the exact exported entry used by C, including the neighbouring modules and the effect assembly.
pub fn stub_target(i: u32) -> Address {
    match i {
        0 => Address::new(c_functions::rc_camera_zone as *const () as usize),
        1 => Address::new(c_functions::rc_camera_sector as *const () as usize),
        2 => Address::new(c_functions::rc_active_camera as *const () as usize),
        3 => Address::new(c_functions::rc_effect_creator as *const () as usize),
        4 => Address::new(c_functions::rc_controllable_a as *const () as usize),
        5 => Address::new(c_functions::rc_controllable_b as *const () as usize),
        6 => Address::new(c_functions::rc_scene_sector6 as *const () as usize),
        7 => Address::new(c_functions::rc_scene_zone7 as *const () as usize),
        8 => Address::new(rc_active8_entry as *const () as usize),
        9 => Address::new(c_functions::rc_scene_sector9 as *const () as usize),
        10 => Address::new(c_functions::rc_scene_sector10 as *const () as usize),
        11 => Address::new(c_functions::rc_context_events as *const () as usize),
        12 => Address::new(c_functions::rc_zone_test as *const () as usize),
        13 => Address::new(c_functions::rc_lane_camera as *const () as usize),
        14 => Address::new(c_functions::rc_activate_pass as *const () as usize),
        15 => Address::new(c_functions::rc_activate_update_a as *const () as usize),
        16 => Address::new(c_functions::rc_activate_update_b as *const () as usize),
        17 => Address::new(c_functions::rc_collect as *const () as usize),
        18 => Address::new(c_functions::rc_shape_update as *const () as usize),
        19 => Address::new(c_functions::rc_shape_interval as *const () as usize),
        20 => Address::new(c_functions::rc_xs_external as *const () as usize),
        21 => Address::new(c_functions::rc_xs_distance as *const () as usize),
        22 => Address::new(c_functions::rc_probe_crystal as *const () as usize),
        23 => Address::new(c_functions::rc_probe_walk1 as *const () as usize),
        24 => Address::new(c_functions::rc_probe_walk2 as *const () as usize),
        25 => Address::new(c_functions::rc_probe_walk3 as *const () as usize),
        26 => Address::new(c_functions::rc_probe_walk4 as *const () as usize),
        27 => Address::new(c_functions::rc_probe_walk5 as *const () as usize),
        28 => Address::new(c_functions::rc_probe_walk6 as *const () as usize),
        29 => Address::new(c_functions::rc_probe_walk7 as *const () as usize),
        30 => Address::new(c_functions::rc_probe_walk8 as *const () as usize),
        31 => Address::new(c_functions::rc_probe_walk9 as *const () as usize),
        32 => Address::new(c_functions::rc_probe_booster_a as *const () as usize),
        33 => Address::new(c_functions::rc_probe_booster_b as *const () as usize),
        34 => Address::new(c_functions::rc_probe_zone921 as *const () as usize),
        35 => Address::new(c_functions::rc_xs_target as *const () as usize),
        36 => Address::new(c_functions::rc_hw_offset as *const () as usize),
        37 => Address::new(c_functions::rc_hw_set_move as *const () as usize),
        38 => Address::new(c_functions::rc_hw_set_frame as *const () as usize),
        39 => Address::new(c_functions::rc_sound_float as *const () as usize),
        40 => Address::new(c_functions::rc_sound_choice as *const () as usize),
        types::VIEW_STEP_CALL => entry_vsc_step(),
        42 => Address::new(c_functions::rc_fill_area as *const () as usize),
        43 => Address::new(c_functions::rc_fill_render_refresh as *const () as usize),
        44 => entry_tq_sim(),
        45 => entry_tq_check(),
        46 => entry_tq_late(),
        47 => entry_tp_relative_a(),
        48 => entry_tp_relative_b(),
        49 => entry_tp_relative_c(),
        50 => entry_tp_place_a(),
        51 => entry_tp_place_b(),
        52 => entry_tp_filter_call(),
        53 => entry_tp_draw(),
        types::VIEW_ANCHOR_CALL => entry_vsc_anchor_call(),
        55 => entry_tq_arrive(),
        56 => Address::new(c_functions::rc_effect_camera as *const () as usize),
        57 => Address::new(c_functions::rc_rsim_sector as *const () as usize),
        58 => Address::new(c_functions::rc_rsim_cluster as *const () as usize),
        59 => Address::new(c_functions::rc_rsim_position as *const () as usize),
        60 => Address::new(c_functions::rc_fv_offset as *const () as usize),
        61 => Address::new(c_functions::rc_fv_gtr as *const () as usize),
        62 => Address::new(c_functions::rc_fs_pass as *const () as usize),
        63 => Address::new(c_functions::rc_fs_removed as *const () as usize),
        64 => Address::new(c_functions::rc_fs_generate as *const () as usize),
        65 => Address::new(c_functions::rc_fs_exclude as *const () as usize),
        66 => Address::new(c_functions::rc_fs_return as *const () as usize),
        67 => Address::new(rc_ev_entry as *const () as usize),
        types::SCAN_CALL => entry_fsc_density(),
        69 => entry_tk_distance(),
        70 => entry_tp_render(),
        71 => Address::new(c_functions::rc_fill_yield_float as *const () as usize),
        72 => Address::new(c_functions::rc_area_activate as *const () as usize),
        73 => Address::new(c_functions::rc_area_rec_prob as *const () as usize),
        74 => Address::new(c_functions::rc_area_obj_prob as *const () as usize),
        75 => Address::new(c_functions::rc_traffic_rel0 as *const () as usize),
        76 => Address::new(c_functions::rc_traffic_rel1 as *const () as usize),
        77 => Address::new(c_functions::rc_traffic_rel2 as *const () as usize),
        78 => Address::new(c_functions::rc_traffic_rel3 as *const () as usize),
        79 => Address::new(c_functions::rc_traffic_rel4 as *const () as usize),
        80 => Address::new(c_functions::rc_traffic_rel5 as *const () as usize),
        81 => Address::new(c_functions::rc_traffic_rel6 as *const () as usize),
        82 => Address::new(c_functions::rc_traffic_rel7 as *const () as usize),
        83 => Address::new(c_functions::rc_traffic_rel8 as *const () as usize),
        84 => Address::new(c_functions::rc_traffic_rel9 as *const () as usize),
        85 => Address::new(c_functions::rc_traffic_rel10 as *const () as usize),
        86 => Address::new(c_functions::rc_traffic_rel11 as *const () as usize),
        87 => Address::new(c_functions::rc_traffic_rel12 as *const () as usize),
        88 => Address::new(c_functions::rc_traffic_rel13 as *const () as usize),
        89 => Address::new(c_functions::rc_traffic_rel14 as *const () as usize),
        90 => Address::new(c_functions::rc_traffic_rel15 as *const () as usize),
        91 => Address::new(c_functions::rc_mt_wp_filter0 as *const () as usize),
        92 => Address::new(c_functions::rc_mt_wp_filter1 as *const () as usize),
        93 => Address::new(c_functions::rc_mt_wp_filter2 as *const () as usize),
        94 => Address::new(c_functions::rc_mt_wp_filter3 as *const () as usize),
        95 => Address::new(c_functions::rc_mt_wp_filter4 as *const () as usize),
        96 => Address::new(c_functions::rc_mt_wp_emplace0 as *const () as usize),
        97 => Address::new(c_functions::rc_mt_wp_emplace1 as *const () as usize),
        98 => Address::new(c_functions::rc_mt_wp_emplace2 as *const () as usize),
        99 => Address::new(c_functions::rc_xs_player_place as *const () as usize),
        100 => Address::new(c_functions::rc_xs_player_ship as *const () as usize),
        101 => entry_tp_near_view(),
        102 => entry_tp_near_task(),
        103 => Address::new(c_functions::rc_repair_box as *const () as usize),
        107 => Address::new(c_functions::rc_place0 as *const () as usize),
        108 => Address::new(c_functions::rc_place1 as *const () as usize),
        109 => Address::new(c_functions::rc_place2 as *const () as usize),
        110 => Address::new(c_functions::rc_place3 as *const () as usize),
        111 => Address::new(c_functions::rc_place4 as *const () as usize),
        112 => Address::new(c_functions::rc_place5 as *const () as usize),
        113 => Address::new(c_functions::rc_place6 as *const () as usize),
        114 => Address::new(c_functions::rc_place7 as *const () as usize),
        115 => Address::new(c_functions::rc_place8 as *const () as usize),
        116 => Address::new(c_functions::rc_place9 as *const () as usize),
        117 => Address::new(c_functions::rc_place10 as *const () as usize),
        118 => Address::new(c_functions::rc_place11 as *const () as usize),
        119 => Address::new(c_functions::rc_place12 as *const () as usize),
        120 => Address::new(c_functions::rc_place13 as *const () as usize),
        121 => Address::new(c_functions::rc_place14 as *const () as usize),
        122 => Address::new(c_functions::rc_place15 as *const () as usize),
        123 => Address::new(c_functions::rc_place16 as *const () as usize),
        124 => Address::new(c_functions::rc_place17 as *const () as usize),
        125 => Address::new(c_functions::rc_place18 as *const () as usize),
        126 => Address::new(c_functions::rc_place19 as *const () as usize),
        127 => Address::new(c_functions::rc_place20 as *const () as usize),
        128 => Address::new(c_functions::rc_place21 as *const () as usize),
        129 => Address::new(c_functions::rc_place22 as *const () as usize),
        130 => Address::new(c_functions::rc_place23 as *const () as usize),
        131 => Address::new(c_functions::rc_place24 as *const () as usize),
        132 => Address::new(c_functions::rc_place25 as *const () as usize),
        133 => Address::new(c_functions::rc_place26 as *const () as usize),
        134 => Address::new(c_functions::rc_place27 as *const () as usize),
        135 => Address::new(c_functions::rc_place28 as *const () as usize),
        136 => Address::new(c_functions::rc_place29 as *const () as usize),
        137 => Address::new(c_functions::rc_place30 as *const () as usize),
        138 => Address::new(c_functions::rc_place31 as *const () as usize),
        139 => Address::new(c_functions::rc_place32 as *const () as usize),
        104 => Address::new(c_functions::rc_trade_place0 as *const () as usize),
        105 => Address::new(c_functions::rc_trade_place1 as *const () as usize),
        106 => Address::new(c_functions::rc_trade_place2 as *const () as usize),
        _ => Address::NULL,
    }
}

x4::c_api! {
    module "determinism/attention/region_camera" prefix x4rc;
    state {
        rc_field_addresses: [FieldAddress; 74] = FIELD_ADDRESSES;
        rc_k_manager: [c_uint; VIEW_MAX] = MANAGERS;
        rc_k_shadow: [c_uint; VIEW_MAX] = SHADOWS;
        rc_k_cameras: [c_uint; VIEW_MAX] = PAIRS;
        rc_sites: [LoadSite; 26] = LOADS;
        rc_calls: [CallSite; 140] = CALL_SITES;
        rc_jumps: [JumpSite; 12] = JUMP_SITES;
        rc_pins: [Pin; 228] = PINS;
        rc_group_names: [*const c_char; 26] = GROUP_NAMES;
        rc_gone: Volatile<c_long> = STATE.gone;
        rc_universe: Volatile<*mut c_void> = STATE.universe;
        rc_mode: c_int = PARTS.mode;
        rc_installed: c_int = PARTS.installed;
        rc_place_on: c_int = PARTS.place_on;
        rc_lt_prepared: c_int = PARTS.lt_prepared;
        rc_lt_patched: c_int = PARTS.lt_patched;
        rc_lt_patches: u64 = PARTS.lt_patches;
        rc_lt_restores: u64 = PARTS.lt_restores;
        rc_lt_failures: u64 = PARTS.lt_failures;
        rc_lt_calls: u64 = PARTS.lt_calls;
        rc_lt_why: c_int = PARTS.lt_why;
        rc_restored: c_int = PARTS.restored;
        rc_patched: c_int = PARTS.patched;
        rc_armed_groups: c_uint = PARTS.armed_groups;
        rc_installed_groups: c_uint = PARTS.installed_groups;
        rc_page: Address = PARTS.page;
        rc_stubs: Address = PARTS.stubs;
        rc_site_done: [u8; RC_SITES] = PARTS.site_done;
        rc_call_done: [u8; RC_CALLS] = PARTS.call_done;
        rc_jump_done: [u8; RC_JUMPS] = PARTS.jump_done;
        rc_stop: c_uint = PARTS.stop;
        rc_next: c_uint = PARTS.next;
        rc_vp2_zone: Volatile<*mut c_void> = PARTS.vp2_zone;
        rc_vp2_sector: Volatile<*mut c_void> = PARTS.vp2_sector;
        rc_vp2_id: u64 = PARTS.vp2_id;
        rc_vp2_updates: u64 = PARTS.vp2_updates;
        rc_uncovered_ticks: u64 = PARTS.uncovered_ticks;
        rc_uncovered_now: c_uint = PARTS.uncovered_now;
        rc_view_zone: Volatile<*mut c_void> = PARTS.view_zone;
        rc_view_sector: Volatile<*mut c_void> = PARTS.view_sector;
        rc_view_sector58: Volatile<*mut c_void> = PARTS.view_sector58;
        rc_vp2_cluster: Volatile<*mut c_void> = PARTS.vp2_cluster;
        rc_policy: c_int = PARTS.policy;
        rc_picks: Volatile<i64> = PARTS.picks;
        rc_picks_two: Volatile<i64> = PARTS.picks_two;
        rc_hw_others_set: Volatile<i64> = PARTS.hw_others_set;
        rc_hw_others_asked: Volatile<i64> = PARTS.hw_others_asked;
        rc_site_picks: [Volatile<i64>; RC_SITES] = PARTS.site_picks;
        rc_pick_ring: [PickRow; RC_PICK_ROWS] = PICK_RING;
        rc_pick_rows: Volatile<i64> = PARTS.pick_rows;
        rc_pick_rows_ticks: c_uint = PARTS.pick_rows_ticks;
        rc_pick_rows_from: u64 = PARTS.pick_rows_from;
        rc_updates: u64 = PARTS.updates;
        rc_native_frames: u64 = PARTS.native_frames;
        rc_viewpoint_id: u64 = PARTS.viewpoint_id;
        rc_viewpoint_key: u64 = PARTS.viewpoint_key;
        rc_tick: u64 = PARTS.tick;
        rc_effect_own: f32 = PARTS.effect_own;
        rc_effect_held: c_int = PARTS.effect_held;
        rc_early_tick: u64 = PARTS.early_tick;
        rc_early_waits: u64 = PARTS.early_waits;
        rc_join_installs: u64 = PARTS.join_installs;
        rc_join_not_parked: u64 = PARTS.join_not_parked;
        rc_join_busy: u64 = PARTS.join_busy;
        rc_install_tick: u64 = PARTS.install_tick;
        rc_install_waits: u64 = PARTS.install_waits;
        rc_stub_calls: [Volatile<i64>; RC_CALLS] = PARTS.stub_calls;
        rc_context_skipped: Volatile<i64> = PARTS.context_skipped;
        #[c_typedef = "rc_context_fn"]
        rc_context_native: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void)> = PARTS.context_native;
        rc_failures: Volatile<i64> = PARTS.failures;
        rc_stage: CText = PARTS.stage;
        rc_gone_asks: Volatile<i64> = STATE.gone_asks;
        rc_gone_offs: Volatile<i64> = STATE.gone_offs;
        rc_standins_max: c_uint = STATE.standins_max;
        rc_standins_armed: c_uint = STATE.standins_armed;
        rc_k_next: [c_uint; VIEW_MAX] = STATE.k_next;
        rc_more: Volatile<c_long> = STATE.more;
        rc_k_sector: [Volatile<*mut c_void>; VIEW_MAX] = STATE.k_sector;
        rc_k_cluster: [Volatile<*mut c_void>; VIEW_MAX] = STATE.k_cluster;
        rc_k_zone: [Volatile<*mut c_void>; VIEW_MAX] = STATE.k_zone;
        rc_zone_test_native: Option<extern "C" fn(Opaque, *mut f32, Opaque)> = STATE.zone_test_native;
        rc_activate_native: Option<extern "C" fn(Opaque)> = STATE.activate_native;
        rc_collect_native: Option<extern "C" fn(Opaque, *mut Opaque) -> Opaque> = STATE.collect_native;
        rc_lane_camera_native: Option<extern "C" fn(Opaque, *mut f32, Opaque) -> Opaque> = STATE.lane_camera_native;
        rc_traffic_rel_native: Option<extern "C" fn(Opaque, *mut f32, Opaque, u8) -> Opaque> = STATE.traffic_rel_native;
        rc_trade_place_native: Option<extern "C" fn(Opaque, *mut f32, Opaque)> = STATE.trade_place_native;
        rc_bay_place_native: Option<extern "C" fn(Opaque, *mut f32, Opaque, Opaque, c_char, c_char, f64)> = STATE.bay_place_native;
        rc_mt_wp_filter_native: Option<extern "C" fn(Opaque, *mut Opaque)> = STATE.mt_wp_filter_native;
        rc_mt_wp_emplace_native: Option<extern "C" fn(Opaque, *mut MtEmplaceResult, Opaque, *const c_void) -> *mut MtEmplaceResult> = STATE.mt_wp_emplace_native;
        rc_mt_wp_alloc_native: Option<extern "C" fn(Opaque) -> Opaque> = STATE.mt_wp_alloc_native;
        rc_mt_wp_construct_native: Option<extern "C" fn(Opaque, *const c_void)> = STATE.mt_wp_construct_native;
        rc_mt_rbtree_rebalance_native: Option<extern "C" fn(Opaque)> = STATE.mt_rbtree_rebalance_native;
        rc_fill_views: c_int = STATE.fill_views;
        rc_fv_highway: c_uint = STATE.fv_highway;
        rc_fv_thread: c_ulong = STATE.fv_thread;
        rc_fv_camera: [f32; 4] = STATE.fv_camera;
        rc_effect_policy_own: Volatile<i64> = STATE.effect_policy_own;
        rc_effect_policy_standin: Volatile<i64> = STATE.effect_policy_standin;
        rc_effect_policy_near: Volatile<i64> = STATE.effect_policy_near;
        rc_effect_policy_first: Volatile<i64> = STATE.effect_policy_first;
        rc_effect_policy_gone: Volatile<i64> = STATE.effect_policy_gone;
        rc_effect_native: Option<extern "C" fn(Opaque, Opaque, f64, Opaque) -> Opaque> = STATE.effect_native;
        rc_get_offset_native: Option<extern "C" fn(Opaque, Opaque, f64, Opaque)> = STATE.get_offset_native;
        rc_vp_sector: [Volatile<*mut c_void>; VIEW_MAX] = STATE.vp_sector;
        rc_effect_ring: [EffectRow; RC_EFFECT_ROW_RING] = STATE.effect_ring;
        rc_effect_rows: Volatile<i64> = STATE.effect_rows;
        #[c_typedef = "rc_gtr_fn"]
        rc_gtr_native: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque, u8)> = STATE.gtr_native;
        rc_identity: [f32; 16] = STATE.identity;
        rc_poses: [PoseCopy; 2] = STATE.poses;
        rc_pose_side: Volatile<c_long> = STATE.pose_side;
        rc_pose_thread: Volatile<c_ulong> = STATE.pose_thread;
        rc_rsim: c_int = STATE.rsim;
        rc_rsim_view: Volatile<*mut c_void> = STATE.rsim_view;
        rc_fs_cluster_id: u64 = STATE.fs_cluster_id;
        rc_rsim_object: *mut c_void = STATE.rsim_object;
        rc_rsim_parents: Volatile<i64> = STATE.rsim_parents;
        rc_rsim_moved: Volatile<i64> = STATE.rsim_moved;
        rc_rsim_max: f32 = STATE.rsim_max;
        rc_rsim_ancestor_native: [Option<extern "C" fn(Opaque, *mut Opaque, u8) -> *mut Opaque>; 2] = STATE.rsim_ancestor_native;
        rc_rsim_position_native: Option<extern "C" fn(Opaque, *mut f32, Opaque) -> *mut f32> = STATE.rsim_position_native;
        rc_rsim_distance_native: Option<extern "C" fn(Opaque, *mut f32, Opaque, u32, u64, f32) -> f32> = STATE.rsim_distance_native;
        rc_rsim_effects: Volatile<i64> = STATE.rsim_effects;
        rc_rsim_zone_calls: Volatile<i64> = STATE.rsim_zone_calls;
        rc_rsim_zones: Volatile<i64> = STATE.rsim_zones;
        rc_mining_calls: Volatile<i64> = STATE.mining_calls;
        rc_mining_near_count: Volatile<i64> = STATE.mining_near_count;
        rc_mining_foreign: Volatile<i64> = STATE.mining_foreign;
        rc_hw_speed_keyed: Volatile<i64> = STATE.hw_speed_keyed;
        rc_hw_speed_unmapped: Volatile<i64> = STATE.hw_speed_unmapped;
        rc_shape_points: [Volatile<*mut c_void>; VIEW_MAX] = STATE.shape_points;
        rc_shape_sectors: [Volatile<*mut c_void>; VIEW_MAX] = STATE.shape_sectors;
        rc_shape_clusters: [Volatile<*mut c_void>; VIEW_MAX] = STATE.shape_clusters;
        rc_shape_count: Volatile<c_long> = STATE.shape_count;
        rc_shape_keys: [Volatile<i64>; RC_SHAPE_KEYS] = SHAPE_KEY_TABLE;
        rc_shape_aligned: Volatile<i64> = STATE.shape_aligned;
        rc_shape_unmapped: Volatile<i64> = STATE.shape_unmapped;
        rc_shape_near: Volatile<i64> = STATE.shape_near;
        rc_shape_far: Volatile<i64> = STATE.shape_far;
        rc_shape_native: Volatile<i64> = STATE.shape_native;
        rc_shape_unkeyed: Volatile<i64> = STATE.shape_unkeyed;
        rc_shape_update_native: Option<extern "C" fn(Opaque, Opaque, u8) -> c_char> = STATE.shape_update_native;
        rc_shape_interval_native: Option<extern "C" fn(Opaque, Opaque) -> f32> = STATE.shape_interval_native;
        rc_shape_macro_native: Option<extern "C" fn(Opaque) -> *mut u8> = STATE.shape_macro_native;
        rc_shape_rand_native: Option<extern "C" fn(*mut c_void, f32) -> f32> = STATE.shape_rand_native;
        rc_sound_float_native: Option<extern "C" fn(*mut c_void, f32) -> f32> = STATE.sound_float_native;
        rc_sound_choice_native: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> u64> = STATE.sound_choice_native;
        rc_sound_seeds: Volatile<i64> = STATE.sound_seeds;
        rc_xs_external_native: Option<extern "C" fn() -> c_char> = STATE.xs_external_native;
        rc_xs_distance_native: Option<extern "C" fn(Opaque) -> f32> = STATE.xs_distance_native;
        rc_xs_target_native: Option<extern "C" fn(Opaque, *mut Opaque) -> *mut Opaque> = STATE.xs_target_native;
        rc_xs_player_native: Option<extern "C" fn(Opaque, Opaque, Opaque, c_uint) -> f32> = STATE.xs_player_native;
        rc_xs_near: Volatile<i64> = STATE.xs_near;
        rc_xs_far: Volatile<i64> = STATE.xs_far;
        rc_xs_targets: Volatile<i64> = STATE.xs_targets;
        rc_xs_players: Volatile<i64> = STATE.xs_players;
        rc_repair_boxes: Volatile<i64> = STATE.repair_boxes;
        rc_repair_apart: Volatile<i64> = STATE.repair_apart;
        rc_repair_x4: Volatile<i64> = STATE.repair_x4;
        rc_repair_ours: Volatile<i64> = STATE.repair_ours;
        rc_place_asked: [Volatile<i64>; RC_PLACE_KINDS] = STATE.place_asked;
        rc_place_apart: [Volatile<i64>; RC_PLACE_KINDS] = STATE.place_apart;
        rc_place_x4: Volatile<i64> = STATE.place_x4;
        rc_place_ours: Volatile<i64> = STATE.place_ours;
        rc_trade_bays: Volatile<i64> = STATE.trade_bays;
        rc_trade_apart: Volatile<i64> = STATE.trade_apart;
        rc_trade_x4: Volatile<i64> = STATE.trade_x4;
        rc_trade_rest: Volatile<i64> = STATE.trade_rest;
        rc_place_none: Volatile<i64> = STATE.place_none;
        rc_place_helper: Volatile<i64> = STATE.place_helper;
        rc_vpl_count: Option<extern "C" fn() -> c_uint> = STATE.vpl_count;
        rc_vpl_target: Option<extern "C" fn(c_uint) -> u64> = STATE.vpl_target;
        rc_vpl_external: Option<extern "C" fn(c_uint) -> c_int> = STATE.vpl_external;
        rc_vpl_ship: Option<extern "C" fn(c_uint) -> Opaque> = STATE.vpl_ship;
        rc_probe_counts: [[Volatile<i64>; 3]; RC_PROBE_SITES] = STATE.probe_counts;
        rc_probe_crystal_far: Volatile<i64> = STATE.probe_crystal_far;
        rc_probe_distance_native: Option<extern "C" fn(Opaque, Opaque) -> f32> = STATE.probe_distance_native;
        rc_probe_walk_native: Option<extern "C" fn(Opaque, *mut Opaque) -> *mut Opaque> = STATE.probe_walk_native;
        rc_probe_vector_native: Option<extern "C" fn(Opaque, *mut f32, Opaque) -> Opaque> = STATE.probe_vector_native;
        rc_probe_offset_native: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque) -> Opaque> =
            STATE.probe_offset_native;
        rc_hw_rows: Volatile<i64> = STATE.hw_rows;
        rc_hw_from: u64 = STATE.hw_from;
        rc_hw_to: u64 = STATE.hw_to;
        rc_hw_offset_native: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque) -> Opaque> = STATE.hw_offset_native;
        rc_hw_set_native: Option<extern "C" fn(Opaque, f32)> = STATE.hw_set_native;
        rc_hw_now_test: *const f64 = STATE.hw_now_test;
        rc_fill_test: *const FillCalls = STATE.fill_test;
        rc_yield_float_native: Option<extern "C" fn(*mut c_void, f32) -> f32> = STATE.yield_float_native;
        rc_area_activate_native: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque)> =
            STATE.area_activate_native;
        rc_area_transform_native: Option<extern "C" fn(Opaque, *mut f32, Opaque, u8)> =
            STATE.area_transform_native;
        rc_fill_view: c_int = STATE.fill_view;
        rc_fill_frames: Volatile<i64> = STATE.fill_frames;
        rc_fill_cells: Volatile<i64> = STATE.fill_cells;
        rc_fill_nodes: Volatile<i64> = STATE.fill_nodes;
        rc_fill_spawned: Volatile<i64> = STATE.fill_spawned;
        rc_fill_far_off: Volatile<c_long> = STATE.fill_far_off;
        rc_fill_fars: Volatile<i64> = STATE.fill_fars;
        rc_fill_far_checked: Volatile<i64> = STATE.fill_far_checked;
        rc_fill_far_bad: Volatile<i64> = STATE.fill_far_bad;
        rc_effect_views: c_int = STATE.effect_views;
        rc_ev_calls: Volatile<i64> = STATE.ev_calls;
        rc_ev_moved: Volatile<i64> = STATE.ev_moved;
        rc_fill_points: c_uint = STATE.fill_points;
        rc_fv_keeps: Volatile<i64> = STATE.fv_keeps;
        rc_fv_highways: Volatile<i64> = STATE.fv_highways;
        rc_fv_foreign: Volatile<i64> = STATE.fv_foreign;
        rc_fv_offset_native: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque) -> Opaque> = STATE.fv_offset_native;
        rc_fv_factor_test: f32 = STATE.fv_factor_test;
        rc_field_stores: c_int = STATE.field_stores;
        rc_fs_store: [*mut u8; VIEW_MAX] = STATE.fs_store;
        rc_fs_owner: [*mut c_void; VIEW_MAX] = STATE.fs_owner;
        rc_fs_cells: *mut FsCell = STATE.fs_cells;
        rc_fs_current: c_int = STATE.fs_current;
        rc_fs_reader: c_int = STATE.fs_reader;
        rc_fs_reader_held: c_int = STATE.fs_reader_held;
        rc_fs_reader_test: Option<extern "C" fn(c_int)> = STATE.fs_reader_test;
        rc_fs_writer_test: Option<extern "C" fn() -> c_int> = STATE.fs_writer_test;
        rc_fs_reader_passes: Volatile<i64> = STATE.fs_reader_passes;
        rc_fs_reader_yields: Volatile<i64> = STATE.fs_reader_yields;
        rc_fs_gave_way: Volatile<i64> = STATE.fs_gave_way;
        rc_fs_made: Volatile<i64> = STATE.fs_made;
        rc_fs_passes: Volatile<i64> = STATE.fs_passes;
        rc_fs_skips: Volatile<i64> = STATE.fs_skips;
        rc_fs_returns: Volatile<i64> = STATE.fs_returns;
        rc_fs_unloads: Volatile<i64> = STATE.fs_unloads;
        rc_fs_failed: Volatile<i64> = STATE.fs_failed;
        rc_fs_new_test: Option<extern "C" fn(Opaque) -> Opaque> = STATE.fs_new_test;
        rc_fs_unload_test: Option<extern "C" fn(Opaque)> = STATE.fs_unload_test;
        rc_fs_pass_test: Option<extern "C" fn(Opaque)> = STATE.fs_pass_test;
        rc_fs_generate_test: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque, u32, u8) -> u64> = STATE.fs_generate_test;
        rc_fs_exclude_test: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, i32, *mut f32, Opaque)> = STATE.fs_exclude_test;
        rc_fs_return_test: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> c_char> = STATE.fs_return_test;
        rc_fs_field_out_test: Option<extern "C" fn(Opaque, Opaque)> = STATE.fs_field_out_test;
        rc_fs_removed_test: Option<extern "C" fn(Opaque)> = STATE.fs_removed_test;
        rc_fs_abandoned: Volatile<i64> = STATE.fs_abandoned;
        rc_fs_relisted: Volatile<i64> = STATE.fs_relisted;
        rc_fs_insert_test: Option<extern "C" fn(Opaque, Opaque, Opaque)> = STATE.fs_insert_test;
    }
    functions {
        fn tk_squared(x: f32, y: f32, z: f32) -> f32 = traffic_keep::squared(x, y, z);
        fn tk_near(best: f32, near2: f32) -> c_int = x4::c::flag(traffic_keep::near(best, near2));
        fn tk_answer(native: f32, best: f32, enabled: c_int) -> f32 =
            traffic_keep::answer(native, best, enabled != 0);
        fn rc_passes_idle() -> c_int = flag(passes_check::passes_idle());
        fn rc_lt_prepare() = load_traffic::prepare();
        fn rc_place_prepare() = script_place_resolve::prepare();
        fn rc_lt_begin() = load_traffic::begin();
        fn rc_lt_finish() -> c_int = flag(load_traffic::finish());
        fn rc_manager_camera() -> *mut Volatile<*mut c_void> = slot_c(slots_locate::manager_camera());
        fn rc_shadow_player() -> *mut Volatile<*mut c_void> = slot_c(slots_locate::shadow_player());
        fn rc_shadow_camera() -> *mut Volatile<*mut c_void> = slot_c(slots_locate::shadow_camera());
        fn rc_manager2_camera() -> *mut Volatile<*mut c_void> = slot_c(slots_locate::manager2_camera());
        fn rc_k_manager_camera(k: c_uint) -> *mut Volatile<*mut c_void> = slot_c(slots_locate::k_manager_camera(k));
        fn rc_world_gone() -> c_int = flag(world_watch::world_gone());
        fn rc_teardown_watch() = world_watch::teardown_watch();
        fn rc_standin(slot: *mut Volatile<*mut c_void>) -> *mut c_void =
            world_watch::standin(Address::new(slot as usize)).as_c().cast();
        fn rc_write_camera(camera: Address, viewpoint: Opaque) = standin_camera_write::write_camera(camera, viewpoint);
        fn rc_object_two(object: Opaque, kind: c_uint) -> c_int =
            flag(object_standin_resolve::object_two(address(object), kind));
        fn rc_object_k(object: Opaque, kind: c_uint) -> c_int = object_standin_resolve::object_k(address(object), kind);
        fn rc_k_cluster_of(k: c_uint) -> Opaque = Opaque::of_value(object_standin_resolve::k_cluster_of(k).value());
        fn rc_pick_note_full(site: u32, object: Opaque, kind: c_uint, two: c_int, pos: *const f32, ab: *const u32) =
            pick_rows_log::note(site, address(object), kind, two, extra_of(pos, ab));
        fn rc_pick_note_pos(site: u32, object: Opaque, kind: c_uint, two: c_int, pos: *const f32) =
            pick_rows_log::note(site, address(object), kind, two, extra_of(pos, core::ptr::null()));
        fn rc_pick_note(site: u32, object: Opaque, kind: c_uint, two: c_int) =
            pick_rows_log::note(site, address(object), kind, two, Extra::None);
        fn rc_pick_note_ab(site: u32, object: Opaque, kind: c_uint, two: c_int, a: u32, b: u32, pend: u32) =
            pick_rows_log::note(site, address(object), kind, two, Extra::Counters([a, b, pend]));
        fn rc_camera_k(camera: *const c_void) -> c_int = traffic_camera_resolve::camera_k(Address::new(camera as usize));
        fn rc_is_camera2(camera: *const c_void) -> c_int =
            flag(traffic_camera_resolve::is_camera2(Address::new(camera as usize)));
        #[hook] fn rc_zone_test(component: Opaque, out: *mut f32, camera: Opaque) =
            traffic_camera_resolve::zone_test(address(component), Address::new(out as usize), address(camera));
        #[hook] fn rc_lane_camera(camera: Opaque, out: *mut f32, frame_zone: Opaque) -> Opaque = {
            let answer = traffic_camera_resolve::lane_camera(
                address(camera), Address::new(out as usize), address(frame_zone));
            Opaque::of_value(answer.value())
        };
        #[hook] fn rc_traffic_rel0(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(0, a, out, b, flag);
        #[hook] fn rc_traffic_rel1(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(1, a, out, b, flag);
        #[hook] fn rc_traffic_rel2(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(2, a, out, b, flag);
        #[hook] fn rc_traffic_rel3(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(3, a, out, b, flag);
        #[hook] fn rc_traffic_rel4(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(4, a, out, b, flag);
        #[hook] fn rc_traffic_rel5(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(5, a, out, b, flag);
        #[hook] fn rc_traffic_rel6(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(6, a, out, b, flag);
        #[hook] fn rc_traffic_rel7(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(7, a, out, b, flag);
        #[hook] fn rc_traffic_rel8(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(8, a, out, b, flag);
        #[hook] fn rc_traffic_rel9(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(9, a, out, b, flag);
        #[hook] fn rc_traffic_rel10(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(10, a, out, b, flag);
        #[hook] fn rc_traffic_rel11(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(11, a, out, b, flag);
        #[hook] fn rc_traffic_rel12(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(12, a, out, b, flag);
        #[hook] fn rc_traffic_rel13(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(13, a, out, b, flag);
        #[hook] fn rc_traffic_rel14(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(14, a, out, b, flag);
        #[hook] fn rc_traffic_rel15(a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque =
            traffic_rel(15, a, out, b, flag);
        #[hook] fn rc_mt_wp_filter0(traffic: Opaque, wp_vec: *mut Opaque) =
            traffic_camera_resolve::mt_wp_filter(call::MT_WP_FILTER, address(traffic), Address::new(wp_vec as usize));
        #[hook] fn rc_mt_wp_filter1(traffic: Opaque, wp_vec: *mut Opaque) =
            traffic_camera_resolve::mt_wp_filter(call::MT_WP_FILTER + 1, address(traffic), Address::new(wp_vec as usize));
        #[hook] fn rc_mt_wp_filter2(traffic: Opaque, wp_vec: *mut Opaque) =
            traffic_camera_resolve::mt_wp_filter(call::MT_WP_FILTER + 2, address(traffic), Address::new(wp_vec as usize));
        #[hook] fn rc_mt_wp_filter3(traffic: Opaque, wp_vec: *mut Opaque) =
            traffic_camera_resolve::mt_wp_filter(call::MT_WP_FILTER + 3, address(traffic), Address::new(wp_vec as usize));
        #[hook] fn rc_mt_wp_filter4(traffic: Opaque, wp_vec: *mut Opaque) =
            traffic_camera_resolve::mt_wp_filter(call::MT_WP_FILTER + 4, address(traffic), Address::new(wp_vec as usize));
        #[hook] fn rc_mt_wp_emplace0(tree: Opaque, out: *mut MtEmplaceResult, hint: Opaque, wp: *const c_void) -> *mut MtEmplaceResult =
            traffic_camera_resolve::mt_wp_emplace(call::MT_WP_EMPLACE, address(tree), out, address(hint), Address::new(wp as usize));
        #[hook] fn rc_mt_wp_emplace1(tree: Opaque, out: *mut MtEmplaceResult, hint: Opaque, wp: *const c_void) -> *mut MtEmplaceResult =
            traffic_camera_resolve::mt_wp_emplace(call::MT_WP_EMPLACE + 1, address(tree), out, address(hint), Address::new(wp as usize));
        #[hook] fn rc_mt_wp_emplace2(tree: Opaque, out: *mut MtEmplaceResult, hint: Opaque, wp: *const c_void) -> *mut MtEmplaceResult =
            traffic_camera_resolve::mt_wp_emplace(call::MT_WP_EMPLACE + 2, address(tree), out, address(hint), Address::new(wp as usize));
        #[hook] fn rc_repair_box(part: Opaque, out: *mut f32, ship: Opaque, flag: u8) -> Opaque =
            Opaque::of_value(
                repair_box_resolve::repair_box(address(part), Address::new(out as usize), address(ship), flag).value(),
            );
        #[hook] fn rc_place0(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(0, thing, out, space, flag);
        #[hook] fn rc_place1(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(1, thing, out, space, flag);
        #[hook] fn rc_place2(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(2, thing, out, space, flag);
        #[hook] fn rc_place3(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(3, thing, out, space, flag);
        #[hook] fn rc_place4(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(4, thing, out, space, flag);
        #[hook] fn rc_place5(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(5, thing, out, space, flag);
        #[hook] fn rc_place6(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(6, thing, out, space, flag);
        #[hook] fn rc_place7(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(7, thing, out, space, flag);
        #[hook] fn rc_place8(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(8, thing, out, space, flag);
        #[hook] fn rc_place9(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(9, thing, out, space, flag);
        #[hook] fn rc_place10(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(10, thing, out, space, flag);
        #[hook] fn rc_place11(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(11, thing, out, space, flag);
        #[hook] fn rc_place12(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(12, thing, out, space, flag);
        #[hook] fn rc_place13(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(13, thing, out, space, flag);
        #[hook] fn rc_place14(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(14, thing, out, space, flag);
        #[hook] fn rc_place15(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(15, thing, out, space, flag);
        #[hook] fn rc_place16(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(16, thing, out, space, flag);
        #[hook] fn rc_place17(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(17, thing, out, space, flag);
        #[hook] fn rc_place18(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(18, thing, out, space, flag);
        #[hook] fn rc_place19(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(19, thing, out, space, flag);
        #[hook] fn rc_place20(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(20, thing, out, space, flag);
        #[hook] fn rc_place21(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(21, thing, out, space, flag);
        #[hook] fn rc_place22(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(22, thing, out, space, flag);
        #[hook] fn rc_place23(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(23, thing, out, space, flag);
        #[hook] fn rc_place24(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(24, thing, out, space, flag);
        #[hook] fn rc_place25(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(25, thing, out, space, flag);
        #[hook] fn rc_place26(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(26, thing, out, space, flag);
        #[hook] fn rc_place27(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(27, thing, out, space, flag);
        #[hook] fn rc_place28(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(28, thing, out, space, flag);
        #[hook] fn rc_place29(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(29, thing, out, space, flag);
        #[hook] fn rc_place30(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(30, thing, out, space, flag);
        #[hook] fn rc_place31(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(31, thing, out, space, flag);
        #[hook] fn rc_place32(thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque =
            place(32, thing, out, space, flag);
        #[hook] fn rc_trade_place0(ship: Opaque, out: *mut f32, space: Opaque) =
            trade_place_resolve::trade_place(call::TRADE_PLACE, address(ship), Address::new(out as usize), address(space));
        #[hook] fn rc_trade_place1(ship: Opaque, out: *mut f32, space: Opaque) =
            trade_place_resolve::trade_place(call::TRADE_PLACE + 1, address(ship), Address::new(out as usize), address(space));
        #[hook] fn rc_trade_place2(ship: Opaque, out: *mut f32, space: Opaque) =
            trade_place_resolve::trade_place(call::TRADE_PLACE + 2, address(ship), Address::new(out as usize), address(space));
        #[hook] fn rc_activate_pass(traffic: Opaque) = traffic_activation_log::activate(0, address(traffic));
        #[hook] fn rc_activate_update_a(traffic: Opaque) = traffic_activation_log::activate(1, address(traffic));
        #[hook] fn rc_activate_update_b(traffic: Opaque) = traffic_activation_log::activate(2, address(traffic));
        #[hook] fn rc_camera_zone(unused: Opaque, out: *mut Opaque) -> *mut Opaque =
            out_c(standin_answers_get::camera_zone(unused, Address::new(out as usize)));
        #[hook] fn rc_camera_sector(unused: Opaque, out: *mut Opaque, object: Opaque) -> *mut Opaque =
            out_c(standin_answers_get::camera_sector(unused, Address::new(out as usize), address(object)));
        fn rc_is_class(object: Opaque, klass: c_int) -> c_int =
            flag(standin_answers_get::is_class(address(object), klass as u32));
        fn rc_two_sectors() -> c_int = flag(standin_answers_get::two_sectors());
        fn rc_controllable_of(camera: Opaque) -> Address = controllable_resolve::controllable_of(address(camera));
        #[hook] fn rc_controllable_a(unused: Opaque, out: *mut Opaque) -> *mut Opaque =
            out_c(controllable_resolve::controllable(4, unused, Address::new(out as usize)));
        #[hook] fn rc_controllable_b(unused: Opaque, out: *mut Opaque) -> *mut Opaque =
            out_c(controllable_resolve::controllable(5, unused, Address::new(out as usize)));
        fn rc_effect_sector(owner: Address) -> Opaque =
            Opaque::of_value(effect_camera_resolve::owner_sector(owner).value());
        #[hook] fn rc_effect_camera(unused: Opaque, out: Opaque, frame: Address, owner: Address) -> Opaque =
            Opaque::of_value(effect_camera_resolve::effect_camera(unused, address(out), frame, owner).value());
        #[hook] fn rc_active_camera(object: Opaque) -> Opaque =
            Opaque::of_value(standin_answers_get::active_camera(address(object)).value());
        #[hook] fn rc_scene_sector6(unused: Opaque, out: *mut Opaque) -> *mut Opaque = scene(6, unused, out, SceneAnswer::Sector);
        #[hook] fn rc_scene_zone7(unused: Opaque, out: *mut Opaque) -> *mut Opaque = scene(7, unused, out, SceneAnswer::Zone);
        #[hook] fn rc_scene_active8() -> Opaque = Opaque::of_value(standin_answers_get::scene_active().value());
        #[hook] fn rc_scene_sector9(unused: Opaque, out: *mut Opaque) -> *mut Opaque = scene(9, unused, out, SceneAnswer::Sector);
        #[hook] fn rc_scene_sector10(unused: Opaque, out: *mut Opaque) -> *mut Opaque =
            scene(10, unused, out, SceneAnswer::Sector);
        #[hook] fn rc_context_events(camera: Opaque, old_parent: Opaque, new_parent: Opaque) =
            standin_answers_get::context_events(address(camera), old_parent, new_parent);
        fn rc_effect_note(element: u64, context: u64, time: u64) = effect_rows_log::note(element, context, time);
        #[hook] fn rc_effect_creator(a1: Opaque, a2: Opaque, a3: Opaque, a4: Opaque, a5: u64, a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) -> Opaque = {
            stub_count(3);
            effect_rows_log::note(a5, a6, a8);
            let create: CreateEffect = call_target(3).as_c_fn().expect("effect creation");
            create(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12)
        };
        fn rc_effect_row(index: u64, out: *mut c_char, cap: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, cap);
            effect_rows_log::effect_row(index, &mut row)
        };
        #[hook] fn rc_collect(traffic: Opaque, vector: *mut Opaque) -> Opaque = Opaque::of_value(
            traffic_activation_log::collect(address(traffic), Address::new(vector as usize)).value());
        fn rc_thread_time() -> f64 = transform_get::thread_time();
        fn rc_gtr(object: Opaque, out: *mut f32, time: f64, ancestor: Opaque) =
            store_pose(out, transform_get::transform_in(address(object), time, address(ancestor)).m);
        fn rc_pose_latch(worker: c_int, running: c_int) -> c_int = flag(poses_latch::latch(worker != 0, running != 0));
        fn rc_pose_reset() = poses_latch::reset();
        fn rc_addref(component: *mut u8) = region_ancestors_resolve::add_reference(Address::new(component as usize));
        fn rc_cached_ancestor(object: Opaque, klass: c_int, itself: c_int) -> Opaque = Opaque::of_value(
            region_ancestors_resolve::cached_ancestor(address(object), klass as u32, itself != 0).value());
        #[hook] fn rc_rsim_sector(object: Opaque, out: *mut Opaque, itself: u8) -> *mut Opaque = out_c(
            region_ancestors_resolve::rsim_ancestor(Which::Sector, address(object), Address::new(out as usize), itself));
        #[hook] fn rc_rsim_cluster(object: Opaque, out: *mut Opaque, itself: u8) -> *mut Opaque = out_c(
            region_ancestors_resolve::rsim_ancestor(Which::Cluster, address(object), Address::new(out as usize), itself));
        #[hook] fn rc_rsim_position(unused: Opaque, out: *mut f32, cluster: Opaque) -> *mut f32 =
            region_position_get::position(unused, Address::new(out as usize), address(cluster)).as_c().cast();
        fn rc_rsim_distance(object: Opaque, point: *mut f32, space: Opaque, flag: u32, e: u64, f: f32) -> f32 =
            region_position_get::distance(address(object), Address::new(point as usize), address(space), flag, e, f);
        #[hook] fn rc_rsim_zone_sector(zone: Opaque) -> usize = zone_tests_filter::zone_sector(address(zone));
        #[hook] fn rc_mining_near(cluster: Opaque, pos: *const f32, frame: Opaque) -> c_int = flag(
            mining_near_resolve::mining_near(address(cluster), Address::new(pos as usize), address(frame)));
        #[hook] fn rc_hw_speed_seed(runtime: u64) -> u64 = mining_near_resolve::speed_seed(runtime);
        #[hook] fn rc_rsim_zone_kept(zone: Opaque) -> c_uint = zone_tests_filter::zone_kept(address(zone));
        fn rc_shape_record_ok(record: *const u8) -> c_int =
            flag(shape_keys_find::record_ok(Address::new(record as usize)));
        fn rc_shape_record_key(key: u64, owner: *const u8, holder: *const c_void) -> u64 =
            shape_keys_find::record_key(key, Address::new(owner as usize), Address::new(holder as usize));
        fn rc_shape_key_first(key: u64) -> c_int = shape_keys_find::key_first(key);
        fn rc_shape_sector(p: *mut u8) -> *mut c_void =
            shape_interval_compute::shape_sector(Address::new(p as usize)).as_c().cast();
        #[hook] fn rc_shape_update(holder: Opaque, owner: Opaque, force: u8) -> c_char =
            shape_interval_compute::update(address(holder), address(owner), force);
        #[hook] fn rc_shape_interval(holder: Opaque, owner: Opaque) -> f32 =
            shape_interval_compute::interval(address(holder), address(owner));
        #[hook] fn rc_sound_float(state: Opaque, range: f32) -> f32 = {
            let _ = state;
            sound_words_set::sound_float(range)
        };
        #[hook] fn rc_sound_choice(a: Opaque, b: Opaque, c: Opaque, d: Opaque) -> u64 =
            sound_words_set::sound_choice(a, b, c, d);
        fn rc_shape_latch() = shape_points_latch::latch();
        #[hook] fn rc_xs_target(ship: Opaque, out: *mut Opaque) -> *mut Opaque =
            out_c(xs_details_resolve::target(address(ship), Address::new(out as usize)));
        #[hook] fn rc_xs_external() -> c_char = xs_details_resolve::external();
        #[hook] fn rc_xs_distance(ship: Opaque) -> f32 = xs_details_resolve::distance(address(ship));
        #[hook] fn rc_xs_player_place(from: Opaque, ship: Opaque, space: Opaque, flag: c_uint) -> f32 =
            xs_details_resolve::player_distance(types::XS_PLAYER_CALL, from, address(ship), space, flag);
        #[hook] fn rc_xs_player_ship(from: Opaque, ship: Opaque, space: Opaque, flag: c_uint) -> f32 =
            xs_details_resolve::player_distance(types::XS_PLAYER_CALL + 1, from, address(ship), space, flag);
        #[hook] fn rc_probe_crystal(object: Opaque, camera: Opaque) -> f32 =
            camera_probes_count::crystal(address(object), camera);
        #[hook] fn rc_probe_walk1(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(1, unused, out);
        #[hook] fn rc_probe_walk2(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(2, unused, out);
        #[hook] fn rc_probe_walk3(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(3, unused, out);
        #[hook] fn rc_probe_walk4(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(4, unused, out);
        #[hook] fn rc_probe_walk5(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(5, unused, out);
        #[hook] fn rc_probe_walk6(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(6, unused, out);
        #[hook] fn rc_probe_walk7(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(7, unused, out);
        #[hook] fn rc_probe_walk8(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(8, unused, out);
        #[hook] fn rc_probe_walk9(unused: Opaque, out: *mut Opaque) -> *mut Opaque = probe_walk(9, unused, out);
        #[hook] fn rc_probe_booster_a(a: Opaque, out: *mut f32, camera: Opaque) -> Opaque =
            camera_probes_count::vector(10, a, Address::new(out as usize), camera);
        #[hook] fn rc_probe_booster_b(a: Opaque, out: *mut f32, camera: Opaque) -> Opaque =
            camera_probes_count::vector(11, a, Address::new(out as usize), camera);
        #[hook] fn rc_hw_offset(camera: Opaque, out: *mut f32, time: f64, highway: Opaque) -> Opaque =
            highway_rows_log::offset(camera, Address::new(out as usize), time, address(highway));
        #[hook] fn rc_hw_set_move(highway: Opaque, t: f32) = highway_rows_log::set(1, address(highway), t);
        #[hook] fn rc_hw_set_frame(highway: Opaque, t: f32) = highway_rows_log::set(2, address(highway), t);
        fn rc_hw_row(index: u64, out: *mut c_char, cap: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, cap);
            highway_rows_log::row(index, &mut row)
        };
        fn rc_hw_rows_arm(ticks: c_uint, from: c_uint) -> c_int = flag(highway_rows_log::rows_arm(ticks, from));
        fn rc_pick_row(index: u64, out: *mut c_char, cap: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, cap);
            pick_rows_show::pick_row(index, &mut row)
        };
        fn rc_pick_rows_arm(ticks: c_uint, from: u64) -> c_int = flag(pick_rows_show::pick_rows_arm(ticks, from));
        #[hook] fn rc_probe_zone921(camera: Opaque, out: *mut f32, time: f64, frame: Opaque) -> Opaque =
            camera_probes_count::zone921(camera, Address::new(out as usize), time, frame);
        fn rc_thread_class() -> c_uint = thread_class_get::thread_class();
        fn rc_is_below(frame: *mut u8, ancestor: *const c_void) -> c_int =
            flag(thread_class_get::is_below(Address::new(frame as usize), Address::new(ancestor as usize)));
        fn rc_pose_forward(out: *mut f32, lower: *const f32, upper: *const f32) =
            store_pose(out, transform_compute::forward(&load_pose(lower), &load_pose(upper)));
        fn rc_pose_relative(out: *mut f32, ta: *const f32, tb: *const f32) =
            store_pose(out, transform_compute::relative(&load_pose(ta), &load_pose(tb)));
        #[hook] fn rc_pick(object: Opaque, site: u64) -> Opaque =
            Opaque::of_value(stand_ins_resolve::pick(address(object), site).value());
        fn rc_thunk_bytes(site: c_uint, p: *mut u8) -> c_uint =
            policy_thunks_write::thunk_bytes(site, Address::new(p as usize));
        fn rc_ancestor(object: Opaque, klass: c_int) -> Opaque =
            Opaque::of_value(ancestors_find::ancestor(address(object), klass as u32).value());
        fn rc_site_ours(i: c_uint) -> c_int = policy_thunks_write::site_ours(i);
        fn rc_fill_area_tls(tls: *mut u8, sector: Opaque, pos: *mut f32, wares: Opaque, a: c_char, b: c_char, c: c_char, d: c_char, e: c_uint, factor: *mut f32) -> Opaque =
            resource_areas_compute::area_tls(Address::new(tls as usize), sector, Address::new(pos as usize), area_args(wares, [a, b, c, d], e, factor));
        #[hook] fn rc_fill_area(sector: Opaque, pos: *mut f32, wares: Opaque, a: c_char, b: c_char, c: c_char, d: c_char, e: c_uint, factor: *mut f32) -> Opaque =
            resource_areas_compute::area(sector, Address::new(pos as usize), area_args(wares, [a, b, c, d], e, factor));
        #[hook] fn rc_fill_yield_float(state: *mut c_void, range: f32) -> f32 =
            resource_areas_compute::yield_float(state, range);
        fn rc_area_activate_tls(tls: *mut u8, field: Opaque, area: Opaque, list_ptr: Opaque, cell: Opaque, aabb: Opaque) =
            resource_areas_compute::area_activate_tls(Address::new(tls as usize), field, area, list_ptr, cell, aabb);
        #[hook] fn rc_area_activate(field: Opaque, area: Opaque, list_ptr: Opaque, cell: Opaque, aabb: Opaque) =
            resource_areas_compute::area_activate(field, area, list_ptr, cell, aabb);
        #[hook] fn rc_area_rec_prob(state: *mut c_void, range: f32, node: Opaque, area: Opaque) -> f32 =
            resource_areas_compute::area_rec_prob(state, range, node, area);
        #[hook] fn rc_area_obj_prob(state: *mut c_void, range: f32, node: Opaque, area: Opaque) -> f32 =
            resource_areas_compute::area_obj_prob(state, range, node, area);
        #[hook] fn rc_fill_render_refresh(entry: Opaque) = resource_areas_compute::render_refresh(entry);
        fn rc_fill_slot(object: Opaque, offset: c_uint) -> *mut c_void =
            field_objects_apply::slot(address(object), offset).as_c().cast();
        fn rc_fill_radius_sq(field: *mut u8) -> f32 = field_objects_apply::radius_sq(Address::new(field as usize));
        fn rc_fill_calls() -> FillCalls = FillCalls::now();
        fn rc_fill_insert(c: *const FillCalls, field: *mut u8, cell: Opaque, record: Opaque) = field_objects_apply::insert(
            x4::c::refer(c).expect("c"), Address::new(field as usize), address(cell), address(record));
        fn rc_fill_far(record: *const u8, now: f64, at: *const [f32; 3], n: c_uint, radius: f32) -> c_int = flag(
            field_objects_apply::far(Address::new(record as usize), now, x4::c::refer_slice(at, n as usize), radius));
        fn rc_fill_field(c: *const FillCalls, cell: *mut u8, hit: *mut u8, zone: Opaque, at: *const [f32; 3], n: c_uint, now: f64) =
            field_objects_apply::field(x4::c::refer(c).expect("c"), Address::new(cell as usize), Address::new(hit as usize),
                address(zone), x4::c::refer_slice(at, n as usize), now);
        fn rc_fill_next(n: *mut u8) -> *mut u8 = tree_nodes_find::next(Address::new(n as usize)).as_c().cast();
        fn rc_fill_zone_takes(zone: *mut u8) -> c_int = flag(view_points_get::zone_takes(Address::new(zone as usize)));
        fn rc_view_point(i: c_uint) -> Opaque = Opaque::of_value(view_points_get::view_point(i).value());
        #[hook] fn rc_ev_distance(object: Opaque, point: *mut f32, space: Opaque, flag: u32, e: u64, f: f32, sector: *mut Opaque) -> f32 =
            effect_views_resolve::distance(address(object), Address::new(point as usize), address(space), flag, e, f,
                Address::new(sector as usize));
        fn rc_fill_frame_tls(viewpoint: Opaque, tick: u64, tls: *mut u8) -> c_int =
            flag(field_fill_apply::frame_tls(address(viewpoint), tick, Address::new(tls as usize)));
        fn rc_fill_frame(viewpoint: Opaque, tick: u64) -> c_int = flag(field_fill_apply::frame(address(viewpoint), tick));
        fn rc_fv_highway_zone() -> Opaque = Opaque::of_value(field_views_filter::highway_zone().value());
        #[hook] fn rc_fv_offset(camera: Opaque, out: *mut f32, time: f64, zone: Opaque) -> Opaque =
            field_views_filter::offset(camera, Address::new(out as usize), time, zone);
        #[hook] fn rc_fv_gtr(object: Opaque, out: *mut f32, field: Opaque, zone: Opaque, flag: u8) -> Opaque =
            Opaque::of_value(
                field_views_filter::gtr(address(object), Address::new(out as usize), address(field), address(zone), flag)
                    .value(),
            );
        fn rc_fs_read(enter: c_int) = region_readers_apply::read(enter);
        fn rc_fs_reader_yield() = region_readers_apply::reader_yield();
        fn rc_fs_global_store() -> *mut u8 = field_stores_find::global_store().as_c();
        fn rc_fs_level_after(store: Address, previous: Address) -> Address =
            field_stores_find::level_after(store, previous);
        fn rc_fs_store_of(s: c_uint) -> *mut u8 = field_stores_find::store_of(s).as_c();
        fn rc_fs_holder(store: *const u8) -> u64 = field_stores_find::holder(Address::new(store as usize));
        fn rc_fs_slot(holder: u64, level: u32, xyz: *const i32, add: c_int) -> *mut FsCell =
            store_cells_count::slot(holder, level, Address::new(xyz as usize), add != 0).as_c().cast();
        fn rc_fs_table() = store_cells_count::table();
        #[hook] fn rc_fs_generate(entry: Opaque, centre: Opaque, list: Opaque, sector: Opaque, regions: Opaque, size: u32, flag: u8) -> u64 =
            cell_generations_filter::generate(entry, &Generation { centre, list, sector, regions, size, flag });
        #[hook] fn rc_fs_exclude(store: Opaque, a: Opaque, b: Opaque, c: Opaque, size: i32, position: *mut f32, d: Opaque) =
            store_calls_apply::exclude(store, &Exclusion { a, b, c, size, position, d });
        #[hook] fn rc_fs_return(store: Opaque, field: Opaque, object: Opaque, cluster: Opaque) -> c_char =
            record_returns_resolve::record_return(address(store), address(field), address(object), address(cluster));
        #[hook] fn rc_fs_removed(manager: Opaque) = store_calls_apply::removed(address(manager));
        #[hook] fn rc_fs_pass(store: Opaque) = store_passes_apply::pass(store);
        fn rc_fill_chunk(field: *mut u8) -> i32 = field_objects_apply::level(Address::new(field as usize));
        fn rc_fs_holds(store: *mut u8, chunk: i32, pos: *const f32) -> c_int = flag(record_returns_resolve::holds(
            Address::new(store as usize), chunk, Address::new(pos as usize).load_plain::<[f32; 3]>()));
        fn rc_fs_unload_all() = store_passes_apply::unload_all();
        fn rc_fs_stop() = store_passes_apply::stop();
        fn rc_fail(why: CText) -> c_int = fail(why);
        fn rc_disp_to(site: c_uint, target: *const c_void) -> i32 =
            forms_read::disp_to(site, Address::new(target as usize));
        fn rc_rel_to(call: c_uint, target: *const c_void) -> i32 =
            forms_read::rel_to(call, Address::new(target as usize));
        fn rc_reach(d: isize) -> c_int = flag(i32::try_from(d).is_ok());
        fn rc_site_target(i: c_uint) -> c_uint = page::target(i);
        fn rc_slot(i: c_uint) -> Address = page::slot(i);
        fn rc_page_slots() = page_slots();
        fn rc_page_slots_ok() -> c_int = page_slots_ok();
        fn rc_own_effect_distance() -> f32 = own_distance();
        fn rc_effect_hold() -> c_int = effect_hold();
        fn rc_effect_give_back() = give_back_effects();
        fn rc_stub(i: c_uint) -> Address = forms_read::stub(i);
        fn rc_thunk(i: c_uint) -> Address = forms_read::thunk(i).unwrap_or(Address::NULL);
        fn rc_site_original(i: c_uint, out: *mut u8) =
            Address::new(out as usize).store_plain(forms_read::original(i));
        fn rc_site_thunk_form(i: c_uint, out: *mut u8) -> c_int = write_form(out, forms_read::policy_form(i));
        fn rc_site_state(i: c_uint) -> c_int = site_state(i);
        fn rc_call_state(i: c_uint) -> c_int = call_state(i);
        fn rc_jump_stub(i: c_uint) -> Address = forms_read::jump_stub(i).unwrap_or(Address::NULL);
        fn rc_jump_form(i: c_uint, out: *mut u8) -> c_int = write_form(out, forms_read::jump_form(i));
        fn rc_jump_state(i: c_uint) -> c_int = jump_state(i);
        fn rc_read_original(rva: c_uint, copy: *mut u8, size: c_uint) -> c_int =
            flag(pins_check::original(rva, x4::ffi::slice_mut(copy, size as usize)));
        fn rc_pins_ok(groups: c_uint) -> c_int = pins_ok(groups);
        fn rc_cas4(at: c_uint, expected: i32, value: i32) -> c_int =
            flag(compare_code(at, &expected.to_ne_bytes(), &value.to_ne_bytes()));
        fn rc_install_group(g: c_uint) -> c_int = install_group(g);
        fn rc_remove_patches() -> c_int = remove_patches();
        fn rc_hw_speed_stub_bytes(p: Address, resume: *const c_void) -> c_uint =
            jumps::speed(p, Address::new(resume as usize));
        fn rc_hw_wobble_stub_bytes(p: Address, resume: *const c_void) -> c_uint =
            jumps::wobble(p, Address::new(resume as usize));
        fn rc_hw_bump_stub_bytes(p: Address, resume: *const c_void) -> c_uint =
            jumps::bump(p, Address::new(resume as usize));
        fn rc_rsim_zone_stub_bytes(p: Address, at: *const u8) -> c_uint =
            jumps::sector(p, Address::new(at as usize));
        fn rc_rsim_kept_stub_bytes(p: Address, at: *const u8) -> c_uint =
            jumps::kept(p, Address::new(at as usize));
        fn rc_jump_stub_bytes(i: c_uint, p: Address, resume: *const c_void) -> c_uint =
            jumps::write(i, p, Address::new(resume as usize));
        fn rc_alloc_near(size: c_uint, protect: c_ulong) -> Address = pages_allocate::near(size, protect);
        fn rc_write_stubs() -> c_int = flag(stubs_write::write());
        fn rc_stub_target(i: c_uint) -> Opaque = Opaque::of_value(stub_target(i).value());
        fn rc_stub_move(i: c_uint) -> c_uint = stubs_check::move_bytes(i);
        fn rc_unwind() -> c_int = unwind();
        fn rc_stubs_owned() -> c_int = stubs_owned();
        fn rc_arm(group: c_int) -> c_int = flag(groups_arm::arm(group));
        fn rc_standins_arm(n: c_uint) -> c_int = flag(groups_arm::standins(n));
        fn rc_frame(tick: u64) -> c_int = cameras_update::frame(tick);
        fn rc_frame_body(tick: u64, full: c_int) -> c_int = cameras_update::update(tick, full != 0);
        fn rc_join_point(tick: u64) -> c_int = join_install::point(tick);
        fn rc_join_install(tick: u64) -> c_int = join_install::admission(tick);
        fn rc_state_owned() -> c_int = flag(ownership_check::state_owned());
        fn rc_owned() -> c_int = flag(ownership_check::owned());
        fn rc_group_owned(g: c_uint) -> c_int = flag(ownership_check::group_owned(g));
        fn rc_group_stop(g: c_uint) -> c_uint = ownership_check::group_stop(g);
        fn rc_stop_reason() -> c_uint = stop_reason();
        fn rc_check() -> c_int = ownership_check::check();
        fn rc_standins_off() = patches_restore::standins_off();
        fn rc_restore() = patches_restore::restore();
        fn rc_status(out: *mut c_char, capacity: usize) -> c_int = {
            let snapshot = status::read();
            assert!(!out.is_null() || capacity == 0, "rc_status: out");
            status::write(&mut x4::Row::begin_c(out, capacity), &snapshot)
        };
    }
    lua {
        lua_region_camera = lua_export::region_camera;
        lua_region_camera_standins = lua_export::standins;
        lua_region_camera_uncovered = lua_export::uncovered;
        lua_region_camera_frame = lua_export::frame;
        lua_region_camera_effect_row = lua_export::effect_row;
        lua_region_camera_policy_rows = lua_export::policy_rows;
        lua_region_camera_policy_row = lua_export::policy_row;
        lua_region_camera_highway_rows = lua_export::highway_rows;
        lua_region_camera_highway_row = lua_export::highway_row;
        lua_region_camera_status = lua_export::camera_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn crash_note(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
        fn quiet_mode() -> c_int = "qc_mode";
        fn set_quiet_mode(value: c_int) = "qc_mode = value";
        fn scan_mode() -> c_int = "fsc_mode";
        fn set_scan_mode(value: c_int) = "fsc_mode = value";
        fn pass_mode() -> c_int = "tp_mode";
        fn set_pass_mode(value: c_int) = "tp_mode = value";
        fn set_page(value: Address) = "rc_page = value";
        fn set_site_done(i: c_uint, done: u8) = "rc_site_done[i] = done";
        fn set_call_done(i: c_uint, done: u8) = "rc_call_done[i] = done";
        fn set_jump_done(i: c_uint, done: u8) = "rc_jump_done[i] = done";
        fn install_scenes() -> c_int = "vsc_install()";
        fn remove_scenes() -> c_int = "vsc_remove()";
        fn scene_jump(out: Address, resume: Address) -> c_uint = "vsc_fpc_frame_stub_bytes(out, resume)";
        fn queue_jump(out: Address) -> c_uint = "tq_early_stub_bytes(out)";
        fn traffic_jump(out: Address) -> c_uint = "tp_hook_stub_bytes(out)";
        fn traffic_start_jump(out: Address) -> c_uint = "tp_start_stub_bytes(out)";
        fn traffic_end_jump(out: Address) -> c_uint = "tp_end_stub_bytes(out)";
        fn entry_vsc_step() -> Address = "(unsigned char *)(void *)vsc_step";
        fn entry_tq_sim() -> Address = "(unsigned char *)(void *)tq_sim";
        fn entry_tq_check() -> Address = "(unsigned char *)(void *)tq_check";
        fn entry_tq_late() -> Address = "(unsigned char *)(void *)tq_late";
        fn entry_tp_relative_a() -> Address = "(unsigned char *)(void *)tp_relative_a";
        fn entry_tp_relative_b() -> Address = "(unsigned char *)(void *)tp_relative_b";
        fn entry_tp_relative_c() -> Address = "(unsigned char *)(void *)tp_relative_c";
        fn entry_tp_place_a() -> Address = "(unsigned char *)(void *)tp_place_a";
        fn entry_tp_place_b() -> Address = "(unsigned char *)(void *)tp_place_b";
        fn entry_tp_filter_call() -> Address = "(unsigned char *)(void *)tp_filter_call";
        fn entry_tp_draw() -> Address = "(unsigned char *)(void *)tp_draw";
        fn entry_vsc_anchor_call() -> Address = "(unsigned char *)(void *)vsc_anchor_call";
        fn entry_tq_arrive() -> Address = "(unsigned char *)(void *)tq_arrive";
        fn entry_fsc_density() -> Address = "(unsigned char *)(void *)fsc_density";
        fn entry_tk_distance() -> Address = "(unsigned char *)(void *)tk_distance";
        fn entry_tp_render() -> Address = "(unsigned char *)(void *)tp_render";
        fn entry_tp_near_view() -> Address = "(unsigned char *)(void *)tp_near_view";
        fn entry_tp_near_task() -> Address = "(unsigned char *)(void *)tp_near_task";
        fn set_hook_only(thread: c_ulong) = "tp_render_state.only = thread";
        fn count_failure() = "InterlockedIncrement64(&rc_failures)";
        fn exchange_effect(at: Address, value: i32) = "InterlockedExchange((volatile LONG *)at, value)";
        fn restore_highway_c(rva: c_uint, copy: *mut u8, size: c_uint) =
            "hwp_original_view(rva, copy, size), x4te_original_view(rva, copy, size)";
        fn view_cas_bytes(at: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(at, expected, value, n)";
        fn active() -> c_int = "stats.active != 0";
        fn boot_mode() -> c_int = "boot_mode != 0";
        fn boot_phase() -> c_int = "boot_phase != 0";
        fn views_installed() -> c_int = "view_installed";
        fn traffic_installed() -> c_int = "mt_installed";
        fn region_sync() -> c_int = "mt_region.mode == MT_SYNC";
        fn traffic_sync() -> c_int = "mt_traffic.mode == MT_SYNC";
        fn scene_slots_native() -> c_int = "vsc_slots_native()";
        fn stubs() -> Address = "rc_stubs";
        fn set_stubs(value: Address) = "rc_stubs = value";
        fn allocate_at(at: Address, size: c_uint, protect: c_ulong) -> Address =
            "(unsigned char *)VirtualAlloc(at, size, MEM_RESERVE | MEM_COMMIT, protect)";
        fn set_policy(value: c_int) = "rc_policy = value";
        fn clear_first_toggle() = "rc_next = 0";
        fn clear_first_counts() = "rc_updates = rc_native_frames = rc_viewpoint_id = rc_viewpoint_key = 0";
        fn clear_install_times() = "rc_install_tick = rc_install_waits = 0";
        fn clear_failures() = "rc_failures = 0";
        fn clear_first_ancestors() = "rc_view_zone = rc_view_sector = NULL";
        fn clear_stub_count(i: c_uint) = "rc_stub_calls[i] = 0";
        fn set_installed_groups(mask: c_uint) = "rc_installed_groups = mask";
        fn clear_second_view() = "rc_vp2_zone = rc_vp2_sector = NULL";
        fn clear_second_updates() = "rc_vp2_updates = 0";
        fn clear_skipped() = "rc_context_skipped = 0";
        fn clear_sector_pair() = "rc_view_sector58 = rc_vp2_cluster = NULL";
        fn reset_picks() = "rc_picks = rc_picks_two = rc_hw_others_set = rc_hw_others_asked = 0";
        fn clear_site_picks(i: c_uint) = "rc_site_picks[i] = 0";
        fn clear_probes() = "memset((void *)rc_probe_counts, 0, sizeof(rc_probe_counts))";
        fn clear_jump_done() = "memset(rc_jump_done, 0, sizeof(rc_jump_done))";
        fn set_uncovered_ticks(value: u64) = "rc_uncovered_ticks = value";
        fn set_uncovered(value: c_uint) = "rc_uncovered_now = value";
        fn reset_traffic_rows() = "tq_reset()";
        fn reset_traffic_pass() = "tp_reset()";
        fn reset_traffic_keep() = "tk_reset()";
        fn reset_field_scan() = "fsc_reset()";
        fn reset_quiet_cells() = "qc_reset()";
        fn arm_scenes() = "vsc_armed = 1";
        fn set_before_refresh() = "view_before_refresh = vsc_before_refresh";
        fn set_refresh_hold() = "view_refresh_hold = vsc_refresh_hold";
        fn set_mode(value: c_int) = "rc_mode = value";
        fn count_native_frame() = "++rc_native_frames";
        fn next_camera() -> c_uint = "rc_next";
        fn set_view_zone(value: Address) = "rc_view_zone = value";
        fn set_view_sector(value: Address) = "rc_view_sector = value";
        fn set_view_sector58(value: Address) = "rc_view_sector58 = value";
        fn toggle_first() = "rc_next ^= 1";
        fn scene_frame(tick: u64) -> c_int = "vsc_frame(tick)";
        fn clear_second_ancestors() = "rc_vp2_zone = rc_vp2_sector = rc_vp2_cluster = NULL";
        fn set_vp2_zone(value: Address) = "rc_vp2_zone = value";
        fn set_vp2_sector(value: Address) = "rc_vp2_sector = value";
        fn set_vp2_cluster(value: Address) = "rc_vp2_cluster = value";
        fn count_second_update() = "++rc_vp2_updates";
        fn set_second_id(id: u64) = "rc_vp2_id = id";
        fn set_first_identity(key: u64, id: u64) = "rc_viewpoint_key = key, rc_viewpoint_id = id";
        fn set_tick(tick: u64) = "rc_tick = tick";
        fn count_update() = "++rc_updates";
        fn worker_parked() -> c_int = "mt_worker_parked()";
        fn set_install_tick(tick: u64) = "rc_install_tick = tick";
        fn count_install_wait() -> u64 = "++rc_install_waits";
        fn patched() -> c_int = "rc_patched";
        fn site_done(i: c_uint) -> u8 = "rc_site_done[i]";
        fn call_done(i: c_uint) -> u8 = "rc_call_done[i]";
        fn jump_done(i: c_uint) -> u8 = "rc_jump_done[i]";
        fn scenes_owned() -> c_int = "vsc_owned()";
        fn prior_failures() -> i64 = "InterlockedCompareExchange64(&rc_failures, 0, 0)";
        fn set_stop(reason: c_uint) = "(rc_stop = reason)";
        fn stop_scenes() = "InterlockedExchange(&vsc_active, 0)";
        fn set_stage(stage: CText) = "(rc_stage = stage)";
        fn set_patched(value: c_int) = "(rc_patched = value)";
        fn set_restored(value: c_int) = "(rc_restored = value)";
        fn set_installed(value: c_int) = "(rc_installed = value)";
        fn set_armed_groups(groups: c_uint) = "(rc_armed_groups = groups)";
        fn disarm_scenes() = "(vsc_armed = 0)";
        fn clear_before_refresh() = "(view_before_refresh = NULL)";
        fn clear_refresh_hold() = "(view_refresh_hold = NULL)";
        fn armed_groups() -> c_uint = "rc_armed_groups";
        fn installed() -> c_int = "rc_installed";
        fn page() -> Address = "rc_page";
        fn world_going() -> c_int = "mt_world_going()";
        fn region_task() -> Address = "mt_task(&mt_region)";
        fn region_pass_idle(task: Address) -> c_int = "mt_pass_idle(&mt_region, task)";
        fn traffic_task() -> Address = "mt_task(&mt_traffic)";
        fn traffic_ready(task: Address) -> c_int = "mt_ready(&mt_traffic, task)";
        fn vp2_sector() -> Opaque = "rc_vp2_sector";
        fn vp2_cluster() -> Opaque = "rc_vp2_cluster";
        fn policy() -> c_int = "rc_policy";
        fn pick_rows_ticks() -> c_uint = "rc_pick_rows_ticks";
        fn picks_count() = "InterlockedIncrement64(&rc_picks)";
        fn picks_two_count() = "InterlockedIncrement64(&rc_picks_two)";
        fn site_picks_count(i: c_uint) = "InterlockedIncrement64(&rc_site_picks[i])";
        fn pick_rows_from() -> u64 = "rc_pick_rows_from";
        fn pick_row_put(row: &PickRow) =
            "rc_pick_ring[(uint64_t)(InterlockedIncrement64(&rc_pick_rows) - 1) % RC_PICK_ROWS] = *row";
        fn world_key(runtime: u64, class: &mut c_uint) -> u64 = "world_identity_key(runtime, class)";
        fn stub_count(call: c_uint) = "InterlockedIncrement64(&rc_stub_calls[call])";
        fn thread_word() -> u64 = "tp_thread_word()";
        fn build_dump(traffic: Address) = "tp_build_dump(traffic)";
        fn view_zone() -> Opaque = "rc_view_zone";
        fn view_sector() -> Opaque = "rc_view_sector";
        fn view_sector58() -> Opaque = "rc_view_sector58";
        fn vp2_zone() -> Opaque = "rc_vp2_zone";
        fn hw_others_asked_count() = "InterlockedIncrement64(&rc_hw_others_asked)";
        fn hw_others_set_count() = "InterlockedIncrement64(&rc_hw_others_set)";
        fn pick_rows_count() -> i64 = "InterlockedCompareExchange64(&rc_pick_rows, 0, 0)";
        fn pick_row_get(index: u64, row: &mut PickRow) = "*row = rc_pick_ring[index]";
        fn pick_rows_set(ticks: c_uint, from: u64) =
            "rc_pick_rows = 0, rc_pick_rows_ticks = ticks, rc_pick_rows_from = from";
        fn context_skipped_count() = "InterlockedIncrement64(&rc_context_skipped)";
        fn context_test() -> Address = "(unsigned char *)(void *)rc_context_native";
        fn seated_ship(k: c_uint) -> Address = "pslots[k].seated ? (unsigned char *)pslots[k].ship : NULL";
        fn lift_latch(now: f64) = "pflift_shape_latch(now)";
        fn lift_match(owner: Address, runtime: u64) -> c_int = "pflift_shape_count && pflift_shape_match(owner, runtime)";
        fn lift_forced_add() = "(void)InterlockedIncrement64(&pflift_forced)";
        fn lift_native_add() = "(void)InterlockedIncrement64(&pflift_native)";
        fn lift_future_add() = "(void)InterlockedIncrement64(&pflift_future)";
        fn view_latched() -> c_uint = "view_latched";
        fn issued_tick() -> u64 = "stats.issued";
        fn mining_dist2(f: &[f32; 16], v: &[f32; 16], pos: Address) -> f32 =
            "rc_mining_dist2(*f, *v, (const float *)pos)";
        fn mining_is_near(best: f32) -> c_int = "rc_mining_is_near(best)";
        fn live_sector(zone: Address) -> Address = "(unsigned char *)tz_live_sector((const unsigned char *)zone)";
        fn ui_thread() -> u32 = "ui_thread";
        fn count_pose_skips() = "InterlockedIncrement64(&mt_pose_skips)";
        fn count_pose_latches() = "InterlockedIncrement64(&mt_pose_latches)";
        fn count_pose_native() = "InterlockedIncrement64(&mt_pose_native)";
        fn count_pose_stale() = "InterlockedIncrement64(&mt_pose_stale)";
        fn count_pose_other_time() = "InterlockedIncrement64(&mt_pose_other_time)";
        fn count_pose_hits() = "InterlockedIncrement64(&mt_pose_hits)";
        fn count_pose_composed() = "InterlockedIncrement64(&mt_pose_composed)";
        fn view_count() -> c_uint = "view_count";
        fn vpl_slot_count() -> c_uint = "vpl_slot_count()";
        fn vpl_soft_target(k: c_uint) -> u64 = "vpl_soft_target(k)";
        fn vpl_external_view(k: c_uint) -> c_int = "vpl_external_view(k)";
        fn pilot_count() -> c_uint = "pilot_slot_count";
        fn pilot_ship(i: c_uint) -> Address = "pilot_slots[i].resolved ? pilot_slots[i].object : NULL";
        fn world_portable(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn probe_count(site: c_uint, class: c_uint) = "InterlockedIncrement64(&rc_probe_counts[site][class])";
        fn view_point_object(i: c_uint) -> Address = "(unsigned char *)x4_component_pointer(view_points[i])";
        fn view_id(i: c_uint) -> u64 = "view_ids[i]";
        fn readers_enter() = "ppar_readers_enter()";
        fn readers_leave() = "ppar_readers_leave()";
        fn readers_lock_owned() -> c_int = "((CRITICAL_SECTION *)(X4P(PPAR_READERS_LOCK)))->OwningThread != NULL";
        fn quiet_skip() -> c_int = "qc_mode == QC_SKIP";
        fn quiet_generate(native: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque, u32, u8) -> u64>, reader: c_int, entry: Opaque, centre: Opaque, list: Opaque, sector: Opaque, regions: Opaque, size: u32, flag: u8, result: &mut u64) -> c_int =
            "qc_generate(native, reader, entry, centre, list, sector, regions, size, flag, result)";
        fn quiet_pass_new() = "qc_new_pass()";
        fn traffic_pass_c(out: *mut c_char, size: usize) = "tp_status(out, size)";
        fn scenes_armed() -> c_int = "vsc_armed";
        fn scenes_c(out: *mut c_char, size: usize) = "vsc_status(out, size)";
        fn traffic_early() -> u64 = "(uint64_t)tq_early_count";
        fn traffic_late() -> u64 = "(uint64_t)tq_late_count";
        fn traffic_sim() -> u64 = "(uint64_t)tq_sim_count";
        fn traffic_outside() -> u64 = "(uint64_t)tq_outside_count";
        fn probe_calls(site: c_uint, class: c_uint) -> u64 = "(uint64_t)rc_probe_counts[site][class]";
        fn site_picks(i: c_uint) -> u64 = "(uint64_t)rc_site_picks[i]";
        fn installed_groups() -> c_uint = "rc_installed_groups";
        fn mode() -> c_int = "rc_mode";
        fn frame_tick() -> u64 = "rc_tick";
        fn viewpoint_id() -> u64 = "rc_viewpoint_id";
        fn viewpoint_key() -> u64 = "rc_viewpoint_key";
        fn updates() -> u64 = "rc_updates";
        fn native_frames() -> u64 = "rc_native_frames";
        fn restored() -> c_int = "rc_restored";
        fn stage() -> CText = "rc_stage";
        fn failures() -> i64 = "rc_failures";
        fn stub_calls(i: c_uint) -> u64 = "(uint64_t)rc_stub_calls[i]";
        fn install_tick() -> u64 = "rc_install_tick";
        fn install_waits() -> u64 = "rc_install_waits";
        fn context_skipped() -> u64 = "(uint64_t)rc_context_skipped";
        fn picks() -> u64 = "(uint64_t)rc_picks";
        fn picks_two() -> u64 = "(uint64_t)rc_picks_two";
        fn others_set() -> u64 = "(uint64_t)rc_hw_others_set";
        fn others_asked() -> u64 = "(uint64_t)rc_hw_others_asked";
        fn pick_rows() -> i64 = "rc_pick_rows";
        fn uncovered_ticks() -> u64 = "rc_uncovered_ticks";
        fn uncovered() -> c_uint = "rc_uncovered_now";
        fn stop_reason() -> c_uint = "rc_stop";
    }
    c_vars {
        #[thread_own] YIELD_CTX: YieldCtx = "rc_yield_ctx";
    }
    constants {
        #[c_define = "(X4_RVA_MASS_TRAFFIC_SWITCH_ON_PASS + 0x31au)"] RC_LT_SITE = traffic_once::SITE;
        QC_CHECK = lua_export::CHECK;
        QC_SKIP = lua_export::SKIP;
        FSC_CHECK = lua_export::CHECK;
        FSC_SKIP = lua_export::SKIP;
        TP_OBSERVE = lua_export::OBSERVE;
        TP_VIEW = lua_export::VIEW;
        #[c_define] RCF_MANAGER = x4::data::region_manager::global::INSTANCE.rva;
        #[c_define] RCF_RADII = x4::data::region::global::RADIUS_ROWS.rva;
        #[c_define] RCF_VIEW_INDEX = x4::data::component::global::VIEW_CACHE_INDEX.rva;
        #[c_define] RCF_VIEW_INDEX_ALT = x4::data::component::global::VIEW_CACHE_LATEST_INDEX.rva;
        #[c_define] RCF_RSIM_SECTOR_SITE = x4::data::region_manager::proposed::site::RUN_PASS_CACHED_SECTOR_SITE.rva;
        #[c_define] RCF_RSIM_CLUSTER_SITE = x4::data::region_manager::proposed::site::RUN_PASS_CACHED_CLUSTER_SITE.rva;
        #[c_define] RCF_CACHED_CLUSTER = x4::data::component::proposed::function::GET_CACHED_CLUSTER.rva;
        #[c_define] RCF_RSIM_POSITION_SITE = x4::data::region_manager::proposed::site::RUN_PASS_CACHED_POSITION_SITE.rva;
        #[c_define] RCF_EFFECT_DISTANCE_SITE = x4::data::effect_field::proposed::site::MOVE_DISTANCE_SITE.rva;
        #[c_define] RCF_QUIET_BOUNDS = x4::data::region::proposed::pin::GET_BOUNDS.rva;
        #[c_define] RCF_QUIET_TRANSFORM = x4::data::component::proposed::function::GET_WORLD_TRANSFORM.rva;
        #[c_define] RCF_QUIET_LIST_LOCK = x4::data::region::global::FIELD_LISTS_LOCK.rva;
        #[c_define] RCF_ZONE_SECTOR_SITE = x4::data::region::proposed::site::GENERATE_ENTRY_ZONE_SECTOR_SITE.rva;
        #[c_define] RCF_ZONE_SECTOR_WALK = x4::data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_WALK;
        #[c_define] RCF_ZONE_SECTOR_FOUND = x4::data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_FOUND;
        #[c_define] RCF_ZONE_SECTOR_NONE = x4::data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_NONE;
        #[c_define] RCF_ZONE_SECTOR_UNTESTED = x4::data::region::proposed::GENERATE_ENTRY_ZONE_SECTOR_UNTESTED;
        #[c_define] RCF_ZONE_REMOVED_SITE = x4::data::region::proposed::site::GENERATE_ENTRY_ZONE_REMOVED_SITE.rva;
        #[c_define] RCF_ZONE_REMOVED_KEEP = x4::data::region::proposed::GENERATE_ENTRY_ZONE_REMOVED_KEEP;
        #[c_define] RCF_ZONE_REMOVED_SKIP = x4::data::region::proposed::pin::GENERATE_ENTRY_ZONE_REMOVED_SKIP.rva;
        #[c_define] RCF_VECTOR_INSERT = x4::data::std::proposed::function::VECTOR_INSERT.rva;
        #[c_define] RCF_FV_OFFSET_SITE = x4::data::field::proposed::site::MOVE_CAMERA_OFFSET_SITE.rva;
        #[c_define] RCF_CAMERA_OFFSET = x4::data::camera::proposed::function::GET_OFFSET_97A300.rva;
        #[c_define] RCF_FV_GTR_SITE = x4::data::field::site::MOVE_TRANSFORM_SITE.rva;
        #[c_define] RCF_FV_FACTOR = x4::data::field::global::KEEP_RADIUS_FACTOR.rva;
        #[c_define] RCF_FS_RUN_BLOCK = x4::data::region_manager::proposed::RUN_PASS_BLOCK;
        #[c_define] RCF_FS_RUN_SITE = x4::data::region_manager::proposed::site::RUN_PASS_CALL_SITE.rva;
        #[c_define] RCF_FS_REMOVED_SITE = x4::data::region_manager::proposed::site::RUN_REMOVED_FIELDS_SITE.rva;
        #[c_define] RCF_FS_GENERATE_SITE = x4::data::region_manager::proposed::site::RUN_PASS_GENERATE_SITE.rva;
        #[c_define] RCF_FS_EXCLUDE_SITE = x4::data::region::proposed::site::GENERATE_ENTRY_EXCLUDE_SITE.rva;
        #[c_define] RCF_FS_RETURN_SITE = x4::data::field::proposed::site::REMOVE_OBJECT_RETURN_RECORD_SITE.rva;
        #[c_define] RCF_FIELD_REMOVE_OBJECT = x4::data::field::proposed::function::REMOVE_OBJECT_EDC9A0.rva;
        #[c_define] RCF_SCAN_LOOP = x4::data::region::proposed::pin::GENERATE_ENTRY_SCAN_LOOP_BLOCK.rva;
        #[c_define] RCF_SCAN_SITE = x4::data::region::proposed::site::GENERATE_ENTRY_DENSITY_SITE.rva;
        #[c_define] RCF_SCAN_TAIL = x4::data::region::proposed::pin::GENERATE_ENTRY_SCAN_TAIL_BLOCK.rva;
        #[c_define] RCF_SCAN_FIELD_LOAD = x4::data::region::proposed::pin::GENERATE_ENTRY_SCAN_FIELD_LOAD_BLOCK.rva;
        #[c_define] RCF_REGION_DENSITY = x4::data::region::proposed::function::GET_DENSITY.rva;
        #[c_define] RCF_FALLOFF_CONTAINS = x4::data::boundary::proposed::function::FALLOFF_CONTAINS_96E910.rva;
        #[c_define] RCF_TUBE_CONTAINS = x4::data::spline_tube_boundary::proposed::function::CONTAINS.rva;
        #[c_define] RCF_GROUP_TEST = x4::data::boundary_list::proposed::function::POINT_INCLUDED_NOT_EXCLUDED_96E800.rva;
        #[c_define] RCF_SHAPE_CONTAINS = x4::data::boundary::proposed::pin::CONTAINS.rva;
        #[c_define] RCF_CAPSULE_TEST = x4::data::cylinder_boundary::proposed::pin::CAPSULE_SHAPE_TEST.rva;
        #[c_define] RCF_SPHERE_TEST = x4::data::sphere_boundary::proposed::pin::SHAPE_TEST.rva;
        #[c_define] RCF_BOX_TEST = x4::data::box_boundary::proposed::function::SHAPE_TEST.rva;
        #[c_define] RCF_FIELD_OFFSET_OWN = x4::data::field::proposed::pin::RESOURCE_OBJECT_FIELD_GET_OFFSET.rva;
        #[c_define] RCF_FIELD_OFFSET_NONE = x4::data::field::proposed::pin::GET_OFFSET.rva;
        #[c_define] RCF_FIELD_OFFSET_FOG = x4::data::field::proposed::pin::VOLUMETRIC_FOG_FIELD_GET_OFFSET.rva;
        #[c_define] RCF_FIELD_OFFSET_CLOUD = x4::data::field::proposed::pin::VOLUMETRIC_CLOUD_FIELD_GET_OFFSET.rva;
        #[c_define = "X4_RVA_STUB_RETURN_TRUE"] RCF_FIELD_TRUE = x4::data::stub::rva::RETURN_TRUE;
        #[c_define] RCF_FIELD_FALSE = x4::data::lib::proposed::pin::RETURN_FALSE.rva;
        #[c_define] RC_OFF = 0_i32;
        #[c_define = "X4_OFF_EFFECT_OBJECT_CREATE_FRAME_TIME"] RC_EFFECT_TIME = x4::data::effect_object::proposed::CREATE_FRAME_TIME;
        #[c_define = "RCF_VIEW_INDEX"] RC_VIEW_INDEX = component::global::VIEW_CACHE_INDEX.rva;
        #[c_define = "RCF_VIEW_INDEX_ALT"] RC_VIEW_INDEX_ALT = component::global::VIEW_CACHE_LATEST_INDEX.rva;
        #[c_define] RC_FILL_MANAGER = x4::data::region_manager::global::INSTANCE.rva;
        #[c_define] RC_FILL_RADII = x4::data::region::global::RADIUS_ROWS.rva;
        #[c_define] RC_FV_FACTOR = x4::data::field::global::KEEP_RADIUS_FACTOR.rva;
        #[c_define] RC_THUNK_SITES = types::THUNK_SITES;
        #[c_define] RC_SCAN_CALL = types::SCAN_CALL;
        #[c_define] RC_VIEW_STEP_CALL = types::VIEW_STEP_CALL;
        #[c_define] RC_VIEW_ANCHOR_CALL = types::VIEW_ANCHOR_CALL;
        #[c_define] RC_PICK_ROWS = types::PICK_ROWS;
        #[c_define] RC_GET_OFFSET = x4::data::camera::proposed::function::GET_OFFSET_97A300.rva;
        #[c_define] RC_EFFECT_POSROT = x4::data::pos_rot::proposed::global::IDENTITY_POSROT_ROWS.rva;
        #[c_define] RC_FS_ENTRY = x4::data::region_entry::proposed::SIZE;
        #[c_define] RC_PAGE_SIZE = types::PAGE_SIZE;
        #[c_define] RC_STUB_SIZE = types::STUB_SIZE;
        #[c_define] RC_CUTSCENE = x4::data::cutscene_manager::global::INSTANCE.rva;
        #[c_define] RC_SETTINGS = x4::data::settings::global::INSTANCE.rva;
        #[c_define] RC_UNIVERSE = x4::data::universe::global::INSTANCE.rva;
        #[c_define] RC_SETTINGS_SHADOW = types::SETTINGS_SHADOW;
        #[c_define] RC_THUNKS = types::THUNKS;
        #[c_define] RC_JUMP_STUBS = types::JUMP_STUBS;
        #[c_define] RC_PINS = types::PIN_COUNT;
        VIEW_MAX = VIEW_MAX;
        #[c_define] RC_MANAGER = MANAGER;
        #[c_define] RC_MANAGER2 = MANAGER2;
        #[c_define] RC_SHADOW = SHADOW;
        #[c_define] RC_SHADOW2 = types::SHADOW2;
        #[c_define] RC_CAMERAS2 = types::CAMERAS2;
        #[c_define] RC_CALLS = types::CALLS;
        #[c_define] RC_JUMPS = types::JUMPS;
        #[c_define] RC_PROBE = row_group::PROBE;
        #[c_define] RC_STOP_REASON = types::stop::GENERAL;
        #[c_define = "166u"] RC_MINING_STOP = types::stop::MINING;
        #[c_define = "167u"] RC_XS_STOP = types::stop::XS;
        #[c_define = "168u"] RC_PROBE_STOP = types::stop::PROBE;
        #[c_define = "169u"] RC_HIGHWAY_ROWS_STOP = types::stop::HIGHWAY_ROWS;
        #[c_define] RC_FIELDS = group::FIELDS;
        #[c_define] RC_HIGHWAY = group::HIGHWAY;
        #[c_define] RC_SCENES = group::SCENES;
        #[c_define] RC_POLICY = group::POLICY;
        #[c_define] RC_SHAPE_REFRESH = group::SHAPE_REFRESH;
        #[c_define] RC_SOUND = group::SOUND;
        #[c_define] RC_VIEW_SCENES = group::VIEW_SCENES;
        #[c_define] RC_TRAFFIC_PASS = group::TRAFFIC_PASS;
        #[c_define] RC_FIELD_STORES = group::FIELD_STORES;
        #[c_define] RC_REGION_SIM = group::REGION_SIM;
        #[c_define] RC_EFFECT_VIEWS = group::EFFECT_VIEWS;
        #[c_define] RC_INSTALL_WAITS = types::INSTALL_WAITS;
        #[c_define] RC_REGION = group::REGION;
        #[c_define] RC_TRAFFIC = group::TRAFFIC;
        #[c_define] RC_CONTEXT = group::CONTEXT;
        #[c_define] RC_VIEW = types::VIEW_MODE;
        #[c_define] RC_EFFECT_DISTANCE = types::EFFECT_DISTANCE;
        #[c_define] RC_EFFECT_ATTEMPTS = x4::data::effect_object::global::CREATE_ATTEMPTS.rva;
        #[c_define] RC_EFFECT_CULLS = x4::data::effect_object::global::CREATE_CULLS.rva;
        #[c_define] RC_EFFECTS = group::EFFECTS;
        #[c_define] RC_FIELD_FILL = group::FIELD_FILL;
        #[c_define] RC_TRAFFIC_ROWS = group::TRAFFIC_ROWS;
        #[c_define] RC_GROUPS = group::COUNT;
        #[c_define] RC_BANK = BANK;
        #[c_define] RC_CAMERA_SIZE = CAMERA_SIZE;
        #[c_define] RC_OBJ_R12 = object::R12;
        #[c_define] RC_OBJ_R12_TRAFFIC = object::R12_TRAFFIC;
        #[c_define] RC_OBJ_NONE = object::NONE;
        #[c_define] RC_OBJ_RDI = object::RDI;
        #[c_define = "4"] RC_EFFECT_ROWS = group::EFFECT_ROWS;
        #[c_define] RC_HIGHWAY_SPEED = group::HIGHWAY_SPEED;
        #[c_define] RC_TRAFFIC_VIEWS = group::TRAFFIC_VIEWS;
        #[c_define] RC_FIELD_SCAN = group::FIELD_SCAN;
        #[c_define] RC_QUIET_CELLS = group::QUIET_CELLS;
        #[c_define = "0"] RC_SLOT_MANAGER = slot::MANAGER;
        #[c_define = "2"] RC_SLOT_MANAGER2 = slot::MANAGER2;
        #[c_define] RC_SLOT_SETTINGS = slot::SETTINGS;
        #[c_define] RC_SLOT_UNIVERSE = slot::UNIVERSE;
        #[c_define] RC_SITES = SITES;
        #[c_define] RC_THUNK_SIZE = THUNK_SIZE;
        #[c_define] RC_ZONE_TEST_CALL = call::ZONE_TEST;
        #[c_define] RC_LANE_CAMERA_CALL = call::LANE_CAMERA;
        #[c_define] RC_ACTIVATE_CALL = call::ACTIVATE;
        #[c_define] RC_COLLECT_CALL = call::COLLECT;
        #[c_define] RC_TRAFFIC_REL_CALL = call::TRAFFIC_REL;
        #[c_define] RC_MT_WP_FILTER_CALL = call::MT_WP_FILTER;
        #[c_define] RC_MT_WP_EMPLACE_CALL = call::MT_WP_EMPLACE;
        #[c_define] RC_REPAIR_BOX_CALL = call::REPAIR_BOX;
        #[c_define] RC_PLACE_CALL = call::PLACE;
        #[c_define] RC_PLACE_CALLS = call::PLACES;
        #[c_define] RC_PLACE_KINDS = RC_PLACE_KINDS;
        #[c_define] RC_TRADE_PLACE_CALL = call::TRADE_PLACE;
        #[c_define] RC_BAY_PLACE = x4::data::docking_bay::proposed::pin::SHIP_PLACE.rva;
        #[c_define] RC_MT_WP_TREE_ALLOC = x4::data::mass_traffic::proposed::function::WAYPOINT_TREE_ALLOC.rva;
        #[c_define] RC_MT_WP_TREE_CONSTRUCT = x4::data::mass_traffic::proposed::function::WAYPOINT_TREE_CONSTRUCT.rva;
        #[c_define] RC_MT_RBTREE_REBALANCE = x4::data::mass_traffic::proposed::pin::RBTREE_REBALANCE.rva;
        #[c_define] RC_CAMERAS = CAMERAS;
        #[c_define] RC_EFFECT_ROW_RING = EFFECT_ROWS;
        #[c_define] RC_EFFECT_CAMERA_CALL = EFFECT_CAMERA_CALL;
        #[c_define] RC_CONTEXT_CALL = standin_answers_get::CONTEXT_CALL;
        PILOT_SLOTS = PILOT_LAST_SLOT;
        #[c_define] RC_POSE_DEPTH = POSE_DEPTH;
        #[c_define] RC_RSIM_SECTOR_CALL = RSIM_SECTOR_CALL;
        #[c_define] RC_RSIM_CLUSTER_CALL = RSIM_CLUSTER_CALL;
        #[c_define] RC_RSIM_POSITION_CALL = RSIM_POSITION_CALL;
        #[c_define] RC_RSIM_EFFECT_CALL = RSIM_EFFECT_CALL;
        WORLD_KEY_NONE = WORLD_KEY_NONE;
        #[c_define] RC_SHAPE_UPDATE_CALL = SHAPE_UPDATE_CALL;
        #[c_define] RC_SHAPE_INTERVAL_CALL = SHAPE_INTERVAL_CALL;
        #[c_define] RC_SOUND_CALL = SOUND_CALL;
        #[c_define] RC_SHAPE_KEYS = SHAPE_KEYS;
        #[c_define] RC_SHAPE_RNG_DOMAIN = SHAPE_RNG_DOMAIN;
        #[c_define] RC_XS_TARGET_CALL = XS_TARGET_CALL;
        #[c_define] RC_XS_EXTERNAL_CALL = XS_EXTERNAL_CALL;
        #[c_define] RC_XS_DISTANCE_CALL = XS_DISTANCE_CALL;
        #[c_define] RC_XS_PLAYER_CALL = types::XS_PLAYER_CALL;
        #[c_define] RC_PROBE_CALL = PROBE_CALL;
        #[c_define] RC_PROBE_SITES = PROBE_SITES;
        #[c_define] RC_HWROW_CALL = HWROW_CALL;
        #[c_define] RC_HWROW_RING = HWROW_RING;
        #[c_define] RC_HIGHWAY_ROWS = row_group::HIGHWAY_ROWS;
        #[c_define] RC_MINING = row_group::MINING;
        #[c_define] RC_XS = row_group::XS;
        #[c_define] RC_FILL_AREA_CALL = FILL_AREA_CALL;
        #[c_define] RC_FILL_REFRESH_CALL = FILL_REFRESH_CALL;
        #[c_define] RC_FILL_YIELD_CALL = FILL_YIELD_CALL;
        #[c_define] RC_AREA_ACTIVATE_CALL = AREA_ACTIVATE_CALL;
        #[c_define] RC_AREA_REC_PROB_CALL = AREA_REC_PROB_CALL;
        #[c_define] RC_AREA_OBJ_PROB_CALL = AREA_OBJ_PROB_CALL;
        #[c_define] RC_FILL_AREA_DOMAIN = FILL_AREA_DOMAIN;
        #[c_define] RC_FILL_DOMAIN = FILL_DOMAIN;
        #[c_define] RC_FILL_YIELD_DOMAIN = FILL_YIELD_DOMAIN;
        #[c_define] RC_AREA_REC_PROB_DOMAIN = AREA_REC_PROB_DOMAIN;
        #[c_define] RC_AREA_REC_YIELD_DOMAIN = AREA_REC_YIELD_DOMAIN;
        #[c_define] RC_AREA_OBJ_PROB_DOMAIN = AREA_OBJ_PROB_DOMAIN;
        #[c_define] RC_AREA_OBJ_YIELD_DOMAIN = AREA_OBJ_YIELD_DOMAIN;
        #[c_define] RC_FILL_ENTRIES = FILL_ENTRIES;
        #[c_define] RC_FV_OFFSET_CALL = FV_OFFSET_CALL;
        #[c_define] RC_FV_GTR_CALL = FV_GTR_CALL;
        #[c_define] RC_FV_FAR = FV_FAR;
        #[c_define] RC_FS_CELLS = FS_CELLS;
        #[c_define] RC_FS_RUN_CALL = FS_RUN_CALL;
        #[c_define] RC_FS_REMOVED_CALL = FS_REMOVED_CALL;
        #[c_define] RC_FS_GENERATE_CALL = FS_GENERATE_CALL;
        #[c_define] RC_FS_EXCLUDE_CALL = FS_EXCLUDE_CALL;
        #[c_define] RC_FS_RETURN_CALL = FS_RETURN_CALL;
        #[c_define] RC_FS_STORE_BYTES = FS_STORE_BYTES;
    }
    layouts {
        #[c_typedef] type rc_field_address_t = FieldAddress { name: name, rva: rva, what: what };
        #[c_typedef] type rc_site_t = LoadSite {
            rva: rva, prefix: prefix, slot: slot, group: group, object: object, pad: pad
        };
        #[c_typedef] type rc_call_t = CallSite { rva: rva, target: target, group: group, move: moves, pad: pad };
        #[c_typedef] type rc_jump_t = JumpSite { rva: rva, resume: resume, original: original, group: group };
        #[c_typedef] type rc_pin_t = Pin { rva: rva, size: size, group: group, pad: pad, sha: sha };
        #[c_typedef] type rc_effect_row_t = EffectRow {
            tick: tick, key: key, time: time, now: now, word: word, delay: delay, deferred: deferred,
            klass: klass, unreadable: unreadable
        };
        #[c_typedef] type rc_pose_entry = PoseEntry { object: object, id: id, n: n, chain: chain, m: m };
        #[c_typedef] type rc_pose_copy = PoseCopy { time: time, tick: tick, count: count, e: e };
        #[c_typedef] type rc_yield_ctx_t = YieldCtx {
            yield_seed: yield_seed, area_tick: area_tick, area_sector: area_sector, cell_pos: cell_pos,
            area_pos: area_pos, yield_armed: yield_armed, area_active: area_active
        };
        #[c_typedef] type rc_fill_calls_t = FillCalls { position: position, emplace: emplace, node: node, construct: construct, release: release, refresh: refresh, area: area };
        #[c_typedef] type rc_pick_row_t = PickRow {
            tick: tick, key: key, runtime: runtime, site: site, a: a, b: b, pend: pend, two: two,
            mover: mover, has_pos: has_pos, has_ab: has_ab, pos: pos
        };
        #[c_typedef] type rc_fs_cell_t = FsCell { holder: holder, level: level, x: x, y: y, z: z, owner: owner };
        #[c_typedef] type rc_mt_emplace_result_t = MtEmplaceResult { node: node, inserted: inserted, pad: pad };
    }
}

/// The area call's arguments after the sector and the position.
fn area_args(
    wares: Opaque,
    flags: [c_char; 4],
    e: c_uint,
    factor: *mut f32,
) -> resource_areas_compute::AreaArgs {
    resource_areas_compute::AreaArgs { wares, flags, e, factor: Address::new(factor as usize) }
}

/// A pointer C handed over, as an address.
fn address(pointer: Opaque) -> Address {
    Address::new(pointer.value())
}

/// A policy row's extra from C's two optional arrays: the position (three floats) first, as C's row takes both.
fn extra_of(pos: *const f32, ab: *const u32) -> Extra {
    match (x4::c::refer(pos.cast::<[f32; 3]>()), x4::c::refer(ab.cast::<[u32; 3]>())) {
        (Some(pos), Some(ab)) => Extra::Both(*pos, *ab),
        (Some(pos), None) => Extra::Position(*pos),
        (None, Some(ab)) => Extra::Counters(*ab),
        (None, None) => Extra::None,
    }
}

/// A PosRot C handed over (sixteen floats, C's plain read).
fn load_pose(pose: *const f32) -> [f32; 16] {
    Address::new(pose as usize).load_plain::<[f32; 16]>()
}

/// A PosRot into C's out (sixteen floats, C's plain write).
fn store_pose(out: *mut f32, pose: [f32; 16]) {
    Address::new(out as usize).store_plain(pose);
}

/// X4's GetTransformRelativeTo of `object` in `ancestor` at `time` into `out` (the test's stand-in first; C's call in
/// rc_gtr_x4 with a 0 last argument).
pub fn call_native_gtr(object: Address, out: &mut [f32; 16], time: f64, ancestor: Address) {
    let native: GtrFn = STATE.gtr_native.get().unwrap_or_else(|| {
        x4::image::address(component::function::TRANSFORM_RELATIVE_TO.rva)
            .as_c_fn()
            .expect("GetTransformRelativeTo")
    });
    native(Opaque::of_value(object.value()), out.as_mut_ptr(), time, Opaque::of_value(ancestor.value()), 0);
}

/// X4's Sector (stub 57) or Cluster (stub 58) of `object` into `out` (the test's stand-in first).
pub fn call_native_ancestor(which: Which, object: Opaque, out: Address, itself: u8) -> Address {
    let (slot, call) = match which {
        Which::Sector => (0, RSIM_SECTOR_CALL),
        Which::Cluster => (1, RSIM_CLUSTER_CALL),
    };
    let native: RsimAncestorFn = STATE.rsim_ancestor_native.at(slot).unwrap_or_else(|| {
        call_target(call).as_c_fn().expect("rc_calls[RC_RSIM_SECTOR_CALL / RC_RSIM_CLUSTER_CALL]")
    });
    Address::new(native(object, out.as_c().cast(), itself) as usize)
}

/// X4's position of the region pass's view point in `cluster` into `out` (the test's stand-in first; stub 59).
pub fn call_native_position(unused: Opaque, out: Address, cluster: Address) -> Address {
    let native = position_native();
    Address::new(native(unused, out.as_c().cast(), Opaque::of_value(cluster.value())) as usize)
}

/// The same into our own aligned buffer (the cached answer the simulation's is compared with).
pub fn call_native_position_local(unused: Opaque, cached: &mut Position, cluster: Address) {
    let native = position_native();
    native(unused, cached.v.as_mut_ptr(), Opaque::of_value(cluster.value()));
}

/// The position ask: the test's stand-in, else X4's behind stub 59.
fn position_native() -> RsimPositionFn {
    STATE.rsim_position_native.get().unwrap_or_else(|| {
        call_target(RSIM_POSITION_CALL).as_c_fn().expect("rc_calls[RC_RSIM_POSITION_CALL]")
    })
}

/// X4's squared distance of `object` to `point` in `space` (the test's stand-in first; stub 67).
pub fn call_native_distance(
    object: Address,
    point: Address,
    space: Address,
    flag: u32,
    e: u64,
    f: f32,
) -> f32 {
    let native: RsimDistanceFn = STATE
        .rsim_distance_native
        .get()
        .unwrap_or_else(|| call_target(RSIM_EFFECT_CALL).as_c_fn().expect("rc_calls[RC_RSIM_EFFECT_CALL]"));
    let of = |a: Address| Opaque::of_value(a.value());
    native(of(object), point.as_c().cast(), of(space), flag, e, f)
}

/// The tests' game time for the highway frames (C's rc_hw_now_test), None when not set.
pub fn now_test() -> Option<f64> {
    let at = Address::new(STATE.hw_now_test.get() as usize);
    if at.is_null() { None } else { Some(at.load_plain::<f64>()) }
}

/// A controller's pose at `now` into `pose` through its vtable slot 6 `pose_at` (C's raw call, last argument 1).
pub fn call_pose_at(pose_at: Address, controller: Address, pose: &mut PoseBuffer, now: f64) {
    let native: PoseAtFn = pose_at.as_c_fn().expect("the controller's pose function");
    native(Opaque::of_value(controller.value()), pose.m.as_mut_ptr(), now, 1);
}

/// X4's spline parameter setter of `highway` to `t`: the test's stand-in first, else the function behind stub
/// `call`, or 0x5f7a50 itself without one (the highway frames' direct call).
pub fn call_hw_set(call: Option<u32>, highway: Address, t: f32) {
    let native: HwSetFn = STATE.hw_set_native.get().unwrap_or_else(|| match call {
        Some(call) => call_target(call).as_c_fn().expect("rc_calls[RC_HWROW_CALL + k]"),
        None => x4::image::address(x4::data::highway::proposed::function::SET_SPLINE_PARAMETER_5F7A50.rva)
            .as_c_fn()
            .expect("x4_highway_set_spline_parameter 0x5f7a50"),
    });
    native(Opaque::of_value(highway.value()), t);
}

/// X4's GetOffset of Highway::vfunc674 (the test's stand-in first; stub 36).
pub fn call_hw_offset(camera: Opaque, out: Address, time: f64, highway: Address) -> Opaque {
    let native: ProbeOffsetFn = STATE
        .hw_offset_native
        .get()
        .unwrap_or_else(|| call_target(HWROW_CALL).as_c_fn().expect("rc_calls[RC_HWROW_CALL]"));
    native(camera, out.as_c().cast(), time, Opaque::of_value(highway.value()))
}

/// An anchor walk hook's call at probe site `k`, its out pointer as an address and back.
fn probe_walk(k: u32, unused: Opaque, out: *mut Opaque) -> *mut Opaque {
    out_c(camera_probes_count::walk(k, unused, Address::new(out as usize)))
}

/// X4's soft target getter of `ship` into `out` (the test's stand-in first; stub 35). Returns its answer.
pub fn call_xs_target(ship: Address, out: Address) -> Address {
    let native: XsTargetFn = STATE
        .xs_target_native
        .get()
        .unwrap_or_else(|| call_target(XS_TARGET_CALL).as_c_fn().expect("rc_calls[RC_XS_TARGET_CALL]"));
    Address::new(native(Opaque::of_value(ship.value()), out_c(out)) as usize)
}

/// X4's IsExternalViewActive (the test's stand-in first; stub 20), its byte as X4 gives it.
pub fn call_xs_external() -> c_char {
    let native: XsExternalFn = STATE
        .xs_external_native
        .get()
        .unwrap_or_else(|| call_target(XS_EXTERNAL_CALL).as_c_fn().expect("rc_calls[RC_XS_EXTERNAL_CALL]"));
    native()
}

/// X4's GetCachedDistanceSqToCamera of `ship` (the test's stand-in first; stub 21).
pub fn call_xs_distance(ship: Address) -> f32 {
    let native: XsDistanceFn = STATE
        .xs_distance_native
        .get()
        .unwrap_or_else(|| call_target(XS_DISTANCE_CALL).as_c_fn().expect("rc_calls[RC_XS_DISTANCE_CALL]"));
    native(Opaque::of_value(ship.value()))
}

/// X4's GetCachedDistanceSqTo of `ship` behind stub `call` (the test's stand-in first; stubs 99 and 100).
pub fn call_xs_player(call: u32, from: Opaque, ship: Address, space: Opaque, flag: c_uint) -> f32 {
    let native: XsPlayerFn = STATE
        .xs_player_native
        .get()
        .unwrap_or_else(|| call_target(call).as_c_fn().expect("rc_calls[RC_XS_PLAYER_CALL..]"));
    native(from, Opaque::of_value(ship.value()), space, flag)
}

/// X4's Crystal pass camera distance of `object` (the test's stand-in first; stub `call`).
pub fn call_probe_distance(call: u32, object: Address, camera: Opaque) -> f32 {
    let native: ProbeDistanceFn = STATE
        .probe_distance_native
        .get()
        .unwrap_or_else(|| call_target(call).as_c_fn().expect("rc_calls[RC_PROBE_CALL]"));
    native(Opaque::of_value(object.value()), camera)
}

/// X4's anchor walk behind stub `call` (the test's stand-in first). Returns its answer.
pub fn call_probe_walk(call: u32, unused: Opaque, out: Address) -> Address {
    let native: ProbeWalkFn = STATE
        .probe_walk_native
        .get()
        .unwrap_or_else(|| call_target(call).as_c_fn().expect("rc_calls[RC_PROBE_CALL + k] (walk)"));
    Address::new(native(unused, out_c(out)) as usize)
}

/// X4's booster vector call behind stub `call` (the test's stand-in first).
pub fn call_probe_vector(call: u32, a: Opaque, out: Address, camera: Opaque) -> Opaque {
    let native: ProbeVectorFn = STATE
        .probe_vector_native
        .get()
        .unwrap_or_else(|| call_target(call).as_c_fn().expect("rc_calls[RC_PROBE_CALL + k] (booster)"));
    native(a, out.as_c().cast(), camera)
}

/// X4's GetOffset behind stub `call` (the test's stand-in first).
pub fn call_probe_offset(call: u32, camera: Opaque, out: Address, time: f64, frame: Opaque) -> Opaque {
    let native: ProbeOffsetFn = STATE
        .probe_offset_native
        .get()
        .unwrap_or_else(|| call_target(call).as_c_fn().expect("rc_calls[RC_PROBE_CALL + 12]"));
    native(camera, out.as_c().cast(), time, frame)
}

/// An answered out pointer back to C.
fn out_c(out: Address) -> *mut Opaque {
    out.as_c().cast()
}

/// A scene call (6, 7, 9, 10) with its answer.
fn scene(call: u32, unused: Opaque, out: *mut Opaque, answer: SceneAnswer) -> *mut Opaque {
    out_c(standin_answers_get::scene_ancestor(call, unused, Address::new(out as usize), answer))
}

/// X4's answer of an (unused, out) call behind stub `call` (C's native of calls 0, 1, 4, 5, 6, 7, 9, 10).
pub fn call_native_out(call: u32, unused: Opaque, out: Address) -> Address {
    let native: extern "C" fn(Opaque, *mut Opaque) -> *mut Opaque =
        call_target(call).as_c_fn().expect("rc_calls[call].target");
    Address::new(native(unused, out.as_c().cast()) as usize)
}

/// X4's active camera behind stub `call` (2 or 8; no arguments).
pub fn call_native_active(call: u32) -> Address {
    let native: extern "C" fn() -> Opaque = call_target(call).as_c_fn().expect("rc_calls[call].target");
    address(native())
}

/// SetParent's camera context events as X4 posts them (the test's stand-in first; C's native of call 11).
pub fn call_native_context(camera: Address, old_parent: Opaque, new_parent: Opaque) {
    let target = if context_test().is_null() {
        call_target(standin_answers_get::CONTEXT_CALL)
    } else {
        context_test()
    };
    let native: extern "C" fn(Opaque, Opaque, Opaque) = target.as_c_fn().expect("rc_calls[RC_CONTEXT_CALL]");
    native(Opaque::of_value(camera.value()), old_parent, new_parent);
}

/// X4's effect camera (the test's stand-in first; C's native of call 56).
pub fn call_native_effect(unused: Opaque, out: Address, time: f64, owner: Address) -> Address {
    let native: EffectFn = STATE.effect_native.get().unwrap_or_else(|| {
        call_target(EFFECT_CAMERA_CALL).as_c_fn().expect("rc_calls[RC_EFFECT_CAMERA_CALL]")
    });
    let of = |a: Address| Opaque::of_value(a.value());
    address(native(unused, of(out), time, of(owner)))
}

/// X4's GetOffset (the test's stand-in first): the camera's offset at `time`, seen from `space`, into posrot's
/// translation. All four count: with two, time and space were what the registers held.
pub fn call_native_get_offset(camera: Address, posrot: &mut [u8; 0x40], time: f64, space: Address) {
    let native: GetOffsetFn = STATE
        .get_offset_native
        .get()
        .unwrap_or_else(|| x4::data::camera::proposed::function::GET_OFFSET_97A300.as_c_fn());
    let of = |a: usize| Opaque::of_value(a);
    native(of(camera.value()), of(posrot.as_mut_ptr() as usize), time, of(space.value()));
}

/// X4's IsClass of `object` for `class` through the function its vtable gave (C's call of rc_is_class_fn).
pub fn class_test(is_class: IsClassByte, object: Address, class: u32) -> bool {
    is_class(object.as_c().cast(), class as c_int) != 0
}

/// The pass's zone test as X4 makes it (the test's stand-in first; C's native of call 12).
pub fn call_native_zone_test(component: Address, out: Address, camera: Address) {
    let native: ZoneTestFn = STATE
        .zone_test_native
        .get()
        .unwrap_or_else(|| call_target(call::ZONE_TEST).as_c_fn().expect("rc_calls[RC_ZONE_TEST_CALL]"));
    native(Opaque::of_value(component.value()), out.as_c().cast(), Opaque::of_value(camera.value()));
}

/// The lane builder's camera as X4 answers it (the test's stand-in first; C's native of call 13).
pub fn call_native_lane_camera(camera: Address, out: Address, frame_zone: Address) -> Address {
    let native: LaneCameraFn = STATE
        .lane_camera_native
        .get()
        .unwrap_or_else(|| call_target(call::LANE_CAMERA).as_c_fn().expect("rc_calls[RC_LANE_CAMERA_CALL]"));
    let answer =
        native(Opaque::of_value(camera.value()), out.as_c().cast(), Opaque::of_value(frame_zone.value()));
    address(answer)
}

/// One Mass Traffic simulation 0x3dde10 call hook (calls 75..90).
fn traffic_rel(index: u32, a: Opaque, out: *mut f32, b: Opaque, flag: u8) -> Opaque {
    let answer = traffic_camera_resolve::traffic_relative(
        call::TRAFFIC_REL + index,
        address(a),
        Address::new(out as usize),
        address(b),
        flag,
    );
    Opaque::of_value(answer.value())
}

/// X4's 0x3dde10 behind stub `stub` (the test's stand-in first; C's native of calls 75..90).
pub fn call_native_traffic_rel(stub: u32, a: Address, out: Address, b: Address, flag: u8) -> Address {
    let native: TrafficRelFn = STATE
        .traffic_rel_native
        .get()
        .unwrap_or_else(|| call_target(stub).as_c_fn().expect("rc_calls[RC_TRAFFIC_REL_CALL..]"));
    let answer = native(Opaque::of_value(a.value()), out.as_c().cast(), Opaque::of_value(b.value()), flag);
    address(answer)
}

/// X4's place of a docked ship for a trade's traffic behind stub `stub` (the test's stand-in first; calls 103..105).
pub fn call_native_trade_place(stub: u32, ship: Address, out: Address, space: Address) {
    let native: TradePlaceFn = STATE
        .trade_place_native
        .get()
        .unwrap_or_else(|| call_target(stub).as_c_fn().expect("rc_calls[RC_TRADE_PLACE_CALL..]"));
    native(Opaque::of_value(ship.value()), out.as_c().cast(), Opaque::of_value(space.value()));
}

/// Where `ship` stands in `bay`, in the bay's own frame, by X4 (the test's stand-in first): the platform as it is now
/// when `animated`, else at rest.
pub fn call_bay_place(bay: Address, out: &mut [f32; 16], ship: Address, animated: bool, now: f64) {
    let native: BayPlaceFn = STATE.bay_place_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::docking_bay::proposed::pin::SHIP_PLACE.rva)
            .as_c_fn()
            .expect("docking_bay.ship_place 0x53f280")
    });
    let own = Opaque::of_value(bay.value());
    native(own, out.as_mut_ptr(), Opaque::of_value(ship.value()), own, c_char::from(animated), 0, now);
}

/// One of the 33 calls of script_place_resolve.rs, with C's types.
fn place(index: u32, thing: Opaque, out: *mut f32, space: Opaque, flag: u8) -> Opaque {
    let out = Address::new(out as usize);
    Opaque::of_value(
        script_place_resolve::script_place(index, address(thing), out, address(space), flag).value(),
    )
}

/// X4's BuildLanes 0x8b04f0 waypoint filter behind stub `stub` (the test's stand-in first; calls 91..95).
pub fn call_native_mt_wp_filter(stub: u32, traffic: Address, wp_vec: Address) {
    let native: MtWpFilterFn = STATE
        .mt_wp_filter_native
        .get()
        .unwrap_or_else(|| call_target(stub).as_c_fn().expect("rc_calls[RC_MT_WP_FILTER_CALL..]"));
    native(Opaque::of_value(traffic.value()), wp_vec.as_c().cast());
}

/// X4's BuildLanes 0x8b38b0 0x966d90 emplace behind stub `stub` (the test's stand-in first; calls 96..98).
pub fn call_native_mt_wp_emplace(
    stub: u32,
    tree: Address,
    out: *mut MtEmplaceResult,
    hint: Address,
    wp: Address,
) -> *mut MtEmplaceResult {
    let native: MtWpEmplaceFn = STATE
        .mt_wp_emplace_native
        .get()
        .unwrap_or_else(|| call_target(stub).as_c_fn().expect("rc_calls[RC_MT_WP_EMPLACE_CALL..]"));
    native(Opaque::of_value(tree.value()), out, Opaque::of_value(hint.value()), wp.as_c().cast())
}

/// X4's BuildLanes 0x8b38b0 RB-tree node allocator 0xd03d0 (the test's stand-in first).
pub fn call_mt_wp_alloc(tree: Address) -> Address {
    let native: MtWpAllocFn = STATE.mt_wp_alloc_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::mass_traffic::proposed::function::WAYPOINT_TREE_ALLOC.rva)
            .as_c_fn()
            .expect("waypoint_tree_alloc 0xd03d0")
    });
    address(native(Opaque::of_value(tree.value())))
}

/// X4's BuildLanes 0x8b38b0 RB-tree node value constructor 0x96aa80 (the test's stand-in first).
pub fn call_mt_wp_construct(at: Address, wp: Address) {
    let native: MtWpConstructFn = STATE.mt_wp_construct_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::mass_traffic::proposed::function::WAYPOINT_TREE_CONSTRUCT.rva)
            .as_c_fn()
            .expect("waypoint_tree_construct 0x96aa80")
    });
    native(Opaque::of_value(at.value()), wp.as_c().cast());
}

/// X4's red-black tree insert rebalance leaf 0xb32e0 (the test's stand-in first).
pub fn call_mt_rbtree_rebalance(node: Address) {
    let native: MtRbtreeRebalanceFn = STATE.mt_rbtree_rebalance_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::mass_traffic::proposed::pin::RBTREE_REBALANCE.rva)
            .as_c_fn()
            .expect("rbtree_rebalance 0xb32e0")
    });
    native(Opaque::of_value(node.value()));
}

/// X4's switch-on of a traffic object behind stub `stub` (the test's stand-in first).
pub fn call_native_activate(stub: u32, traffic: Address) {
    let native: ActivateFn = STATE
        .activate_native
        .get()
        .unwrap_or_else(|| call_target(stub).as_c_fn().expect("rc_calls[RC_ACTIVATE_CALL..]"));
    native(Opaque::of_value(traffic.value()));
}

/// X4's collection of a lane build's objects (the test's stand-in first; C's native of call 17).
pub fn call_native_collect(traffic: Address, vector: Address) -> Address {
    let native: CollectFn = STATE
        .collect_native
        .get()
        .unwrap_or_else(|| call_target(call::COLLECT).as_c_fn().expect("rc_calls[RC_COLLECT_CALL]"));
    address(native(Opaque::of_value(traffic.value()), vector.as_c().cast()))
}

/// The mirrored X4 offsets have no C macro (C writes them as numbers): pinned here against the layout C uses.
const _: () =
    assert!(CAMERA_IN_MANAGER == 0xb0 && PLAYER_IN_UNIVERSE == 0x230 && CAMERA_IN_UNIVERSE == 0x3d0);

/// X4's FloatState(word, range) on a word of ours (C's `native(&word, range)`): the draw; the word stepped in place.
pub fn call_float_state(native: RandFn, word: &mut u64, range: f32) -> f32 {
    native((word as *mut u64).cast(), range)
}

/// A shape's bounds through its vtable slot 3 (plain loads, an unchecked call, as C's): the box X4 answered.
pub fn call_native_bounds(shape: Address, buffer: &mut BoundsBuffer) -> Address {
    let vtable = Address::new(shape.load_plain::<usize>());
    let bounds: BoundsFn = Address::new(vtable.offset(SHAPE_BOUNDS_SLOT * 8).load_plain::<usize>())
        .as_c_fn()
        .expect("shape bounds (vtable slot 3)");
    Address::new(bounds(Opaque::of_value(shape.value()), buffer.v.as_mut_ptr()) as usize)
}

/// A shape's bounds function's vtable slot (byte 0x18; no fact names it).
const SHAPE_BOUNDS_SLOT: usize = 3;
