//! What the C unit sees of view points while C code still reads it (tests, neighbours): its C names mapped onto
//! the Rust state and functions, and what it asks of its C neighbours (tools/dev/rust_shell.py writes the shell).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use crate::win_ffi::c_long;
use x4::CText;
use x4::c::*;
use x4::hook::Code;
use x4::patch::{OwnPage, Site, SiteState};

use super::state::*;
use super::types::*;
use super::{
    attention_compute, chains_refresh, changes_log, kept_end, lua_export, objects_filter, patches_install,
    phantoms_arm, status_write, viewpoints_latch,
};

/// C's VIEW_MAX (array lengths below are C's names).
const VIEW_MAX: usize = POINTS_MAX;
/// C's VIEW_SITES: the universe-load sites.
const VIEW_SITES: usize = LOAD_SITES;
/// players/input's PILOT_SLOTS: how many pilot slots there are (compared with C at start).
pub const PILOT_SLOTS: u32 = 8;

/// X4's compute_attention call as SetAttention makes it: the hook's signature.
type AttentionHook = extern "C" fn(x4_component) -> c_int;
/// X4's call of slot 688 as SetAttention makes it: the second hook's signature.
type ActiveHook = extern "C" fn(x4_component, c_int, c_int) -> u8;
/// ConnectTo's SetAttention call: the connect hook's signature.
type ConnectHook = extern "C" fn(x4_component, c_int);
/// The tests' replacement of the UI filter's stack walk (C: unsigned (*)(uint32_t *frames, unsigned capacity)).
pub type UiStackOverride = extern "C" fn(*mut u32, c_uint) -> c_uint;

x4::c_api! {
    module "determinism/attention/view_points" prefix x4view;
    state {
        view_mode: c_int = STATE.mode;
        view_installed: c_int = STATE.installed;
        view_active: Volatile<c_long> = STATE.active;
        view_failures: Volatile<i64> = STATE.failures;
        view_set_attention_override: Option<extern "C" fn(x4_component, c_int)> = STATE.set_attention_override;
        view_points_arming: Arming = STATE.arming;
        view_lock: CRITICAL_SECTION = STATE.lock;
        view_lock_ready: c_int = STATE.lock_ready;
        view_points: [x4_component; VIEW_MAX] = STATE.points;
        view_count: c_uint = STATE.count;
        view_latched: c_uint = STATE.latched;
        view_ids: [u64; VIEW_MAX] = STATE.ids;
        view_points_latched: Before = STATE.before;
        view_points_phantom_set: PhantomShips = STATE.phantom_ships;
        view_tick: u64 = STATE.tick;
        view_depth: c_uint = STATE.depth;
        view_points_counts: Counts = STATE.counts;
        view_page: *mut u8 = STATE.page;
        view_points_sites: Sites = STATE.sites;
        view_loads: [Site; VIEW_SITES] = STATE.loads;
        view_slot_call: Site = STATE.hook_call;
        view_active_call: Site = STATE.active_call;
        view_connect_call: Site = STATE.connect_call;
        view_slots: [u8; VIEW_MAX] = STATE.slots;
        view_point_floors: u64 = STATE.point_floors;
        view_trigger_mode: c_int = STATE.trigger_mode;
        view_trigger_blocked: u64 = STATE.trigger_blocked;
        view_points_filter_counts: FilterCounts = STATE.filter_counts;
        view_ui_mode: c_int = STATE.ui_mode;
        view_ui_stack_override: Option<extern "C" fn(*mut u32, c_uint) -> c_uint> = STATE.ui_stack_override;
        view_rows_armed: c_int = STATE.rows_armed;
        view_points_rows: Rows = STATE.rows;
        view_before_refresh: Option<extern "C" fn(u64)> = STATE.before_refresh;
        view_refresh_hold: Option<extern "C" fn() -> c_int> = STATE.refresh_hold;
        view_refresh_holds: u64 = STATE.refresh_holds;
        view_points_refresh: Refresh = STATE.refresh;
        view_after_connect: Option<extern "C" fn(Opaque)> = STATE.after_connect;
        view_points_phantoms: Phantoms = STATE.phantoms;
        view_points_source: Source = STATE.source;
    }
    functions {
        #[hook] fn view_attention(object: x4_component) -> c_int = attention_compute::attention_hook(object);
        #[hook] fn view_active_answer(object: x4_component, level: c_int, picture: c_int) -> u8 = kept_end::active_hook(object, level, picture);
        #[hook] fn view_connect_attention(object: x4_component, level: c_int) = chains_refresh::connect_hook(object, level);
        fn view_arm(mode: c_int) -> c_int = flag(patches_install::module_arm(Mode(mode)));
        fn view_owned() -> c_int = flag(patches_install::sites_owned());
        fn view_check() -> c_int = flag(patches_install::patches_verify());
        fn view_restore() = patches_install::patches_restore();
        fn view_sites_aim() = patches_install::sites_aim();
        fn view_site_state(index: c_uint) -> c_int = site_state(patches_install::load_site_state(index as usize));
        fn view_call_state() -> c_int = site_state(patches_install::hook_site_state());
        fn view_active_call_state() -> c_int = site_state(patches_install::active_site_state());
        fn view_connect_state() -> c_int = site_state(patches_install::connect_site_state());
        fn view_install_patches() -> c_int = flag(patches_install::patches_write());
        fn view_remove_patches() -> c_int = flag(patches_install::patches_take_back());
        fn view_pins() -> c_int = flag(patches_install::pins_verify());
        fn view_page_near() -> *mut u8 = patches_install::page_find().map_or(core::ptr::null_mut(), OwnPage::as_c);
        fn view_as_original(base: *const u8, rva: c_uint, size: c_uint, copy: *mut u8) -> c_int = original_read(base, rva, size, copy);
        fn view_frame(tick: u64) -> c_int = flag(viewpoints_latch::frame_latch(tick));
        fn view_frame_latch(tick: u64, refresh: c_int) -> c_int = flag(viewpoints_latch::viewpoints_latch(tick, is(refresh)));
        fn view_source_arm(name: CText) -> c_int = flag(viewpoints_latch::source_arm(name.bytes()));
        fn view_mask_arm(mask: f64) -> c_int = flag(viewpoints_latch::mask_arm(mask));
        fn view_present_arm(mode: f64) -> c_int = flag(viewpoints_latch::present_arm(mode));
        fn view_index_of_slot(slot: c_uint) -> c_int = viewpoints_latch::slot_index_find(slot).map_or(-1, |index| index as c_int);
        fn view_refresh_chain(component: x4_component) = chains_refresh::chain_refresh(component);
        fn view_extra_arm(hop: f64, stagger: f64) -> c_int = flag(phantoms_arm::phantoms_arm(hop, stagger));
        fn view_extra_route(saved: *const u64, stops: c_uint) -> c_int = flag(phantoms_arm::route_arm(refer_slice(saved, stops as usize)));
        fn view_extra_engine_lookup(saved: u64, runtime: &mut u64) -> x4_component = phantoms_arm::lookup_saved(saved, runtime);
        fn view_trigger_sites_ok() -> c_int = flag(objects_filter::trigger_sites_verify());
        fn view_trigger_match(trigger: u32) -> c_int = objects_filter::trigger_find(trigger).map_or(-1, |index| index as c_int);
        fn view_trigger_apply(object: x4_component, index: c_int, result: &mut c_int) -> c_int =
            kept_write(objects_filter::trigger_filter(object, usize::try_from(index).ok()), result);
        fn view_triggers_arm(mode: c_int) -> c_int = flag(objects_filter::triggers_arm(FilterMode(mode)));
        fn view_ui_stack(frames: *mut u32, capacity: c_uint) -> c_uint =
            objects_filter::ui_stack_read(refer_slice_mut(frames, capacity as usize)) as c_uint;
        fn view_ui_scope() -> c_uint = objects_filter::ui_scope_get().value();
        fn view_ui_apply(object: x4_component, result: &mut c_int) -> c_int = kept_write(objects_filter::ui_filter(object), result);
        fn view_ui_camera_ok() -> c_int = flag(objects_filter::ui_camera_verify());
        fn view_ui_arm(mode: c_int) -> c_int = flag(objects_filter::ui_arm(FilterMode(mode)));
        fn view_row_note(object: x4_component, level: c_int, camera: c_int) = changes_log::row_log(object, level, camera);
        fn view_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_text(index, out, capacity);
        fn view_caller_add(trigger: u32, caller: u32) = changes_log::callers_count(trigger, caller);
        fn view_caller_note() = changes_log::caller_log();
        fn view_callers_text(out: *mut c_char, capacity: usize) =
            changes_log::callers_text_write(refer_slice_mut(out.cast::<u8>(), capacity));
        fn view_rows_arm() -> c_int = flag(changes_log::rows_arm());
        fn view_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status_write);
    }
    lua {
        lua_view_points = lua_export::view_points;
        lua_view_points_frame = lua_export::view_points_frame;
        lua_view_points_rows = lua_export::view_points_rows;
        lua_view_points_triggers = lua_export::view_points_triggers;
        lua_view_points_ui = lua_export::view_points_ui;
        lua_view_points_source = lua_export::view_points_source;
        lua_view_points_mask = lua_export::view_points_mask;
        lua_view_present = lua_export::view_present;
        lua_view_phantoms = lua_export::view_phantoms;
        lua_view_phantom_route = lua_export::view_phantom_route;
        lua_view_points_row = lua_export::view_points_row;
        lua_view_points_status = lua_export::view_points_status;
        lua_view_points_max = lua_export::view_points_max;
    }
    imports {
        fn company_vision_all() -> c_int = "fpres_vision_all()";
        fn cutscene_cameras_shown() -> c_uint = "vcam_shown";
        fn cutscene_anchors_place() = "vcam_anchors()";
        fn cutscene_shot_note(site: u32) = "vcam_note(site)";
        fn cutscene_cameras_stop() = "vcam_stop()";
        fn cutscene_cameras_latch() = "vcam_latch()";
        fn scope_flags_quick() -> c_uint = "scf_quick(SCF_Q_VIEW)";
        fn scope_flags_compare(walk: c_uint, flags: c_uint) = "scf_compare(SCF_Q_VIEW, walk, flags)";
        fn probe_frame() -> c_long = "InterlockedCompareExchange(&rid_probe_frame, 0, 0)";
        fn ui_move_depth() -> c_long = "InterlockedCompareExchange(&uirep_ui_depth, 0, 0)";
        fn presentation_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn view_scope_thread() -> u32 = "rid_scope_thread";
        fn dispatch_depth() -> c_long = "InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0)";
        fn render_in_slot() -> c_long = "InterlockedCompareExchange(&render_rng_in_slot, 0, 0)";
        fn unwind_compare_on() -> c_long = "InterlockedCompareExchange(&unwind_compare_on, 0, 0)";
        fn unwind_compare_note(longer: c_int, old_scope: c_uint, new_scope: c_uint, tick: u64) =
            "unwind_compare_note(UNWIND_TEST_VIEW_UI, longer, old_scope, new_scope, tick)";
        fn local_runtime_slot(slot: u32) -> c_int = "rid_local_of(slot) != NULL";
        fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none() -> c_uint = "WORLD_KEY_NONE";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn slot_runtime(index: c_uint) -> u64 = "pilot_slots[index].runtime";
        fn slot_object(index: c_uint) -> x4_component =
            "pilot_slots[index].resolved ? x4_component_from_pointer(pilot_slots[index].object) : x4_component_none()";
        fn slot_someone(slot: c_uint, tick: u64) -> c_int = "pilot_slot_someone(slot, tick)";
        fn death_armed() -> c_int = "pdeath_armed";
        fn dead_in_suit(slot: c_uint) -> c_int = "pdeath_slots[slot - 1].state == PDEATH_DEAD && pdeath_slots[slot - 1].in_suit";
        fn seat_ship(slot: c_uint) -> x4_component =
            "pslots[slot].seated && pslots[slot].ship ? x4_component_from_pointer(pslots[slot].ship) : x4_component_none()";
        fn walks_shipless(slot: c_uint) -> c_int = "view_walks_shipless(slot)";
        fn seat_runtime(slot: c_uint) -> u64 = "pslots[slot].runtime";
        fn slot_parent(slot: c_uint) -> x4_component = "view_slot_parent(slot)";
        fn local_slot() -> c_uint = "stats.slot";
        fn view_present() -> c_int = "pilot_view_present";
        fn view_present_set(mode: c_int) = "(pilot_view_present = mode)";
        fn runtime_of_saved(saved: u64) -> u64 = "pilot_reverse(saved)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn camera_post_events_found() -> c_int = "x4_camera_post_events_found()";
        fn original_read(base: *const u8, rva: c_uint, size: c_uint, copy: *mut u8) -> c_int =
            "x4_patch_read_original(base, rva, size, copy)";
    }
    constants {
        VIEW_MAX = POINTS_MAX;
        VIEW_LEVELS = LEVELS;
        VIEW_SITES = LOAD_SITES;
        PILOT_SLOTS = PILOT_SLOTS;
        VIEW_NEEDS = NEEDED_FUNCTIONS;
        VIEW_PAGE_SIZE = PAGE_SIZE;
        VIEW_PAGE_CALL = PAGE_HOOK;
        VIEW_PAGE_UNIVERSE = PAGE_UNIVERSE;
        VIEW_PAGE_ACTIVE = PAGE_ACTIVE;
        VIEW_PAGE_SHADOW = PAGE_SHADOW;
        VIEW_SHADOW_SIZE = SHADOW_SIZE;
        VIEW_STUB_SIZE = STUB_SIZE;
        VIEW_ROW_RING = ROWS_KEPT;
        VIEW_ROW_CHAIN = ROW_CHAIN;
        VIEW_ROW_SEEN = OBJECTS_REMEMBERED;
        VIEW_CALLERS = CALLER_PAIRS;
        VIEW_TRIGGERS = TRIGGERS;
        VIEW_TRIGGER_CAMERA = x4::data::attention::CAMERA_TRIGGERS;
        VIEW_UI_STACK = UI_STACK_FRAMES;
        VIEW_UI_SCOPES = UI_SCOPES;
        VIEW_POINT_FLOOR = POINT_FLOOR;
        VIEW_CLASS_SEARCH_DEPTH = CLASS_SEARCH_DEPTH;
        VIEW_CHAIN_DEPTH = CHAIN_DEPTH;
        VIEW_NEIGHBOURS_MAX = NEIGHBOURS_MAX;
        VIEW_EXTRA_MAX = PHANTOMS_MAX;
        VIEW_EXTRA_STOPS = ROUTE_STOPS_MAX;
        VIEW_MASK_ALL = MASK_ALL;
        VIEW_OFF = Mode::OFF.value();
        VIEW_PLAYERS = Mode::PLAYERS.value();
        VIEW_OBSERVE = Mode::OBSERVE.value();
        VIEW_TRIGGER_OFF = FilterMode::OFF.value();
        VIEW_TRIGGER_BLOCK = FilterMode::BLOCK.value();
        VIEW_TRIGGER_OBSERVE = FilterMode::OBSERVE.value();
        VIEW_UI_OFF = FilterMode::OFF.value();
        VIEW_UI_BLOCK = FilterMode::BLOCK.value();
        VIEW_UI_OBSERVE = FilterMode::OBSERVE.value();
        VIEW_UI_NONE = UiScope::NONE.value();
        VIEW_UI_PRESENT = UiScope::PRESENT.value();
        VIEW_UI_VIEW = UiScope::VIEW.value();
        VIEW_UI_DISPATCH = UiScope::DISPATCH.value();
        VIEW_UI_RENDER = UiScope::RENDER.value();
        VIEW_UI_SLOT6 = UiScope::SLOT6.value();
        VIEW_UI_CAMERA = UiScope::CAMERA.value();
        VIEW_SOURCE_PLAYER = SourceMode::PLAYER.value();
        VIEW_SOURCE_SHIP = SourceMode::SHIP.value();
    }
    layouts {
        type view_points_arming_t = Arming { patched: patched, restored: restored, stage: stage, foreign: foreign };
        type view_points_latched_t = Before { previous: points, previous_zone: zones, previous_zone_id: zone_ids, previous_count: count, source: source, suits: suits, followed: followed, follow_latches: follow_latches, previous_ids: ids };
        type view_points_phantom_set_t = PhantomShips { points: ships, ids: ids, count: count };
        type view_points_counts_t = Counts { frame_calls: frame_calls, frame_evaluations: frame_evaluations, frame_differ: frame_differ, frame_levels: frame_levels, calls: calls, evaluations: evaluations, differ: differ, first_differ: first_differ, refreshes: refreshes, latches: latches, unreadable: unreadable, refreshing: refreshing };
        type view_points_sites_t = Sites { stub_page: stub, connect_on: connect_on, connect_calls: connect_calls, connect_raises: connect_raises, pin_copy: pin_copy };
        type view_points_rows_t = Rows { ring: ring, seen: seen, count: count, started: started, full: full, callers: callers, caller_count: caller_count, caller_other: caller_other };
        type view_points_filter_counts_t = FilterCounts { trigger_counts: trigger_counts, ui_counts: ui_counts, ui_blocked: ui_blocked, ui_local: ui_local };
        type view_points_refresh_t = Refresh { owed: owed, sector_moves: sector_moves };
        type view_points_phantoms_t = Phantoms { routes: routes, players: players, hop: hop_ticks, stagger: stagger_ticks, zone: zones, moves: moves, gone: gone, lookup: lookup };
        type view_points_source_t = Source { mode: mode, armed: armed, ship_misses: ship_misses, slot_mask: slot_mask, masked: masked, nobody: nobody, nobody_mask: nobody_mask };
        type view_row_t = ChangeRow { tick: tick, key: key, vtable: vtable, trigger: trigger, chain: chain, level: level, camera: camera, klass: klass };
        type view_row_seen_t = SeenObject { object: object, level: level, camera: camera };
        type view_caller_t = CallerPair { trigger: trigger, caller: caller, count: count };
        type view_extra_route_t = Route { saved: saved, runtime: runtime, stops: stops };
    }
    c_includes {
        // Kept C part: the needs list the tests read (CORE-REQUESTS.md "B3i follow-up").
        "determinism/attention/view_points/c_kept.h";
        "determinism/attention/view_points/slot_parent.h";
    }
}

/// The code X4's compute_attention call goes through: the hook under its C name.
pub fn attention_hook_code() -> Code {
    Code::of::<AttentionHook>(c_functions::view_attention)
}

/// The code X4's call of slot 688 goes through: the second hook under its C name.
pub fn active_hook_code() -> Code {
    Code::of::<ActiveHook>(c_functions::view_active_answer)
}

/// The code ConnectTo's SetAttention call goes through (via the stub): the connect hook under its C name.
pub fn connect_hook_code() -> Code {
    Code::of::<ConnectHook>(c_functions::view_connect_attention)
}

/// A site's state as C's x4_patch_state gives it: 0 X4's bytes, 1 ours, -1 anything else.
fn site_state(state: SiteState) -> c_int {
    match state {
        SiteState::X4 => 0,
        SiteState::Ours => 1,
        SiteState::Foreign => -1,
    }
}

/// The tests' stack replacement called with a slice (C passes the buffer and its capacity).
pub fn ui_stack_from_override(stack: UiStackOverride, frames: &mut [u32]) -> usize {
    stack(frames.as_mut_ptr(), frames.len() as c_uint) as usize
}

/// A filter's answer in C's shape: 1 and the kept level in `*result`, or 0 and `*result` untouched.
fn kept_write(kept: Option<c_int>, result: &mut c_int) -> c_int {
    match kept {
        Some(level) => {
            *result = level;
            1
        }
        None => 0,
    }
}

/// Row `index` as C's view_row writes it: its length, 0 when there is none or it does not fit.
fn row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let mut row = x4::Row::begin_c(out, capacity);
    if !changes_log::row_text_write(index, &mut row) {
        return 0;
    }
    row.end()
}

/// A C buffer of `count` values as a slice (empty for NULL).
fn refer_slice_mut<'a, T>(pointer: *mut T, count: usize) -> &'a mut [T] {
    x4::ffi::slice_mut(pointer, count)
}
