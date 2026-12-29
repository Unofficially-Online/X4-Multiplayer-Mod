//! What the C unit sees of the runtime IDs while C code still reads them (tools/dev/rust_shell.py), and what they
//! ask of C: the gate's state, the identities, the created hook, the joiner's lists, guidance local, and the kept
//! C parts (the frame registers of c_kept.h, Remove's patch of c_kept_patch.h).
use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::data::{ai_script, ai_script_context, component, destructible, id_registry, md_cue, memory};
use x4::data::{script_event_handler, ui_element, universe_id};
use x4::thunk::Slot;
use x4::{Address, CText, Row};

use super::map_again;
use super::recycle;
use super::sites::{BODY_COUNT, SITE_COUNT};
use super::state::STATE;
use super::types::*;
use super::usage;
use super::x4_needs;
use super::{
    assign_apply, boundary_verify, callers_count, frames_read, head_apply, lists_apply, lua_export, map_read,
    names_read, patch_restore, pins_verify, remove_apply, routes_resolve, rows_log, seal_verify, session_arm,
    status_write,
};

/// The gate's thunk page offset of Remove's slot (C's RID_REMOVE_THUNK; x4/thunk_emit.h's recipe).
pub const REMOVE_SLOT_OFFSET: u32 = 192;
/// Remove's thunk slot.
pub const REMOVE_SLOT: Slot = Slot::at(REMOVE_SLOT_OFFSET);
/// The created hook's thunk page offset (world_created's CREATED_THUNK).
pub const CREATED_SLOT_OFFSET: u32 = 448;
/// The created hook's thunk slot: AssignNewID's original.
pub const CREATED_SLOT: Slot = Slot::at(CREATED_SLOT_OFFSET);

/// SetAttention's object on this stack: rsi of the frame that returns from its handler call (C's
/// rid_setatt_object_native).
pub extern "C" fn setatt_object_native() -> Opaque {
    frame_register(component::proposed::SET_ATTENTION_HANDLER_RETURN, names_read::REGISTER_RSI)
}

/// The owner of a physics body: rdi of the frame that returns to `ret` (C's rid_body_owner_native).
pub extern "C" fn body_owner_native(ret: u32) -> Opaque {
    frame_register(ret, names_read::REGISTER_RDI)
}

/// The joiner's load list (session/join/join_ids.h owns it).
pub fn join_list() -> &'static LocalList {
    refer(join_ids_list()).expect("join_ids_list")
}

/// Guidance local's rule for a stack the site table calls shared (0 none).
pub fn guidance_route_of(frames: &[u32]) -> u32 {
    glocal_route_of(frames.as_ptr(), frames.len() as c_uint)
}

/// A C list pointer as the record (C dereferences it: NULL ends the process).
fn list_of<'a>(list: *const LocalList) -> &'a LocalList {
    refer(list).expect("rid_local_t")
}

/// A C frames pointer and count (C reads them: NULL with a count ends the process).
fn frames_of<'a>(frames: *const u32, count: c_uint) -> &'a [u32] {
    assert!(!frames.is_null() || count == 0, "frames");
    refer_slice(frames, count as usize)
}

/// A C out-parameter C writes (NULL ends the process).
fn out_ref<'a, T>(out: *mut T) -> &'a mut T {
    slice_mut(out, 1).first_mut().expect("out-parameter")
}

/// A caller key's RID_FRAMES frames (C reads them all).
fn key_frames<'a>(frames: *const u32) -> &'a [u32; FRAMES] {
    refer(frames.cast::<[u32; FRAMES]>()).expect("frames")
}

/// A cue name C hands over: its bytes before the NUL, at most RID_CUE (C's loops stop there); None for NULL.
fn cue_text<'a>(cue: CText) -> Option<&'a [u8]> {
    cstr_bounded(cue.as_ptr(), CUE)
}

/// A name buffer of RID_CUE bytes (C writes it: NULL ends the process).
fn name_out<'a>(out: *mut c_char) -> &'a mut [c_char; CUE] {
    slice_mut(out, CUE).try_into().expect("out")
}

/// A record pointer for C.
fn record_pointer(list: Option<&'static LocalList>) -> *mut LocalList {
    list.map_or(core::ptr::null_mut(), |list| (list as *const LocalList).cast_mut())
}

x4::c_api! {
    module "determinism/creation/runtime_ids" prefix x4rid;
    state {
        rid_again_on: c_int = STATE.again_on;
        rid_low_given: u32 = STATE.low_given;
        rid_low_room: u32 = STATE.low_room;
        rid_again_used: u32 = STATE.again_used;
        rid_again_blocks: u32 = STATE.again_blocks;
        rid_again_evict: c_int = STATE.again_evict;
        rid_again_evicted: u32 = STATE.again_evicted;
        rid_spare_back: u32 = STATE.spare_back;
        rid_again_foreign: c_int = STATE.again_foreign;
        rid_floor_heads: u64 = STATE.floor_heads;
        rid_mode: c_int = STATE.mode;
        rid_installed: c_int = STATE.installed;
        rid_restored: c_int = STATE.restored;
        rid_sealed: c_int = STATE.sealed;
        rid_base: u32 = STATE.base;
        rid_head_before: u32 = STATE.head_before;
        rid_cut: u32 = STATE.cut;
        rid_skipped: u32 = STATE.skipped;
        rid_below_base: u32 = STATE.below_base;
        rid_high: u32 = STATE.high;
        rid_free_last: u32 = STATE.free_last;
        rid_free_count: u32 = STATE.free_count;
        rid_free_epoch: u64 = STATE.free_epoch;
        rid_free_digest: u64 = STATE.free_digest;
        rid_free_sum: u64 = STATE.free_sum;
        rid_free_total: u64 = STATE.free_total;
        rid_limit_after: u32 = STATE.limit_after;
        rid_limit: u32 = STATE.limit;
        rid_before: Counts = STATE.before;
        rid_now: Counts = STATE.now;
        rid_original_word: u64 = STATE.original_word;
        rid_patched_word: u64 = STATE.patched_word;
        rid_digest: u64 = STATE.digest;
        rid_frames_done: u64 = STATE.frames_done;
        rid_next_id: u64 = STATE.next_id;
        rid_map_sum: u64 = STATE.map_sum;
        rid_map_min: u64 = STATE.map_min;
        rid_map_max: u64 = STATE.map_max;
        rid_load_sum: u64 = STATE.load_sum;
        rid_map_count: u32 = STATE.map_count;
        rid_map_generations: u32 = STATE.map_generations;
        rid_load_count: u32 = STATE.load_count;
        rid_buckets: [u32; 48] = STATE.buckets;
        rid_failures: Volatile<i64> = STATE.failures;
        rid_dropped: Volatile<i64> = STATE.dropped;
        rid_caller_overflow: Volatile<i64> = STATE.caller_overflow;
        rid_active: Volatile<c_long> = STATE.active;
        rid_stage: CText = STATE.stage;
        rid_remove_native: Option<extern "C" fn(Opaque, u64) -> u64> = STATE.remove_native;
        rid_assign_native: Option<extern "C" fn(Opaque) -> u64> = STATE.assign_native;
        rid_allocate_native: Option<extern "C" fn(usize) -> Opaque> = STATE.allocate_native;
        rid_free_native: Option<extern "C" fn(Opaque)> = STATE.free_native;
        rid_local_on: Volatile<c_long> = STATE.local_on;
        rid_probe_frame: Volatile<c_long> = STATE.probe_frame;
        rid_scope_thread: Volatile<c_ulong> = STATE.scope_thread;
        rid_local_built: c_int = STATE.local_built;
        rid_local: [LocalList; 3] = STATE.local;
        rid_local_now: [LocalList; 3] = STATE.local_now;
        rid_sites: [SiteRow; 65] = STATE.sites;
        rid_local_bodies: [BodyPin; 12] = STATE.local_bodies;
        rid_callers: [Caller; 2048] = STATE.callers;
        rid_caller_count: c_uint = STATE.caller_count;
        rid_callers_late: [Caller; 256] = STATE.callers_late;
        rid_caller_late_count: c_uint = STATE.caller_late_count;
        rid_caller_late_replaced: u64 = STATE.caller_late_replaced;
        rid_ui_elements_on: c_int = STATE.ui_elements_on;
        rid_ui_element_allocs: Volatile<i64> = STATE.ui_element_allocs;
        rid_load_ui_calls: Volatile<i64> = STATE.load_ui_calls;
        rid_load_maps: Volatile<i64> = STATE.load_maps;
        rid_ui_element_misses: Volatile<i64> = STATE.ui_element_misses;
        rid_setatt_object: Option<extern "C" fn() -> Opaque> = STATE.setatt_object;
        rid_body_pending_n: Volatile<c_long> = STATE.body_pending_n;
        rid_body_routed: Volatile<i64> = STATE.body_routed;
        rid_body_misses: Volatile<i64> = STATE.body_misses;
        rid_body_owner: Option<extern "C" fn(u32) -> Opaque> = STATE.body_owner;
        rid_rows_on: c_int = STATE.rows_on;
        rid_row_open: TickRow = STATE.row_open;
        rid_row_ring: [TickRow; 1024] = STATE.row_ring;
        rid_rows: Volatile<i64> = STATE.rows;
        rid_assign_observer: Option<extern "C" fn(c_uint, u64)> = STATE.assign_observer;
    }
    functions {
        fn rid_map() -> Address = map_read::map();
        fn rid_bucket(map: Address, slot: u32, entry: *mut c_uint) -> Address = match map_read::bucket(map, slot) {
            Some((bucket, index)) => {
                *out_ref(entry) = index;
                bucket
            }
            None => Address::new(0),
        };
        fn rid_slot(map: Address, slot: u32) -> *mut Volatile<u64> =
            map_read::slot(map, slot).map_or(core::ptr::null_mut(), |word| word.as_c().cast());
        fn rid_slot_used(map: Address, slot: u32) -> c_int = flag(map_read::slot_used(map, slot));
        fn rid_slot_generation(map: Address, slot: u32) -> u32 = map_read::slot_generation(map, slot);
        fn rid_counts(map: Address) -> Counts = map_read::counts(map);
        fn rid_next(map: Address) -> u64 = map_read::next(map);
        fn rid_spare_take() -> Opaque = Opaque::of_value(map_again::spare_take().value());
        fn rid_spares_free() = map_again::spares_free();
        fn rid_give_low(map: Address) -> c_int = flag(map_again::give_low(map));
        fn rid_apply(map: Address, base: u32) -> c_int = flag(head_apply::apply(map, base));
        fn rid_local_in(map: Address, list: *const LocalList, shared: *mut Fields) =
            *out_ref(shared) = lists_apply::list_in(map, list_of(list));
        fn rid_local_out(map: Address, list: *mut LocalList, shared: *const Fields) =
            lists_apply::list_out(map, list_of(list), refer(shared).expect("shared"));
        fn rid_local_of(slot: u32) -> *mut LocalList = record_pointer(routes_resolve::local_of(slot));
        fn rid_pins() -> c_int = flag(pins_verify::pins());
        #[hook] fn rid_remove(map: Opaque, id: u64) -> u64 = remove_apply::remove(map, id);
        fn rid_remove_call(original: Option<extern "C" fn(Opaque, u64) -> u64>, map: Opaque, id: u64) -> u64 =
            remove_apply::remove_call(original.expect("original"), map, id);
        fn rid_arm(base: u32) -> c_int = flag(session_arm::arm(base));
        fn rid_local_pins() -> c_int = flag(pins_verify::local_pins());
        fn rid_allocate(size: usize) -> Opaque = session_arm::allocate(size);
        fn rid_local_link(map: Address, list: *mut LocalList, block: c_uint, base: Opaque) =
            lists_apply::link(map, list_of(list), block, Address::new(base.value()));
        fn rid_local_build(map: Address) -> c_int = flag(session_arm::build(map));
        fn rid_local_arm() -> c_int = flag(session_arm::local_arm());
        fn rid_scope(open: c_int) = routes_resolve::scope(open != 0);
        fn rid_ui_element_route(frames: *const u32, count: c_uint) -> c_int =
            routes_resolve::ui_element_route(frames_of(frames, count)) as c_int;
        fn rid_body_add(object: Opaque) -> c_int = flag(routes_resolve::body_add(object));
        fn rid_body_clear() = routes_resolve::body_clear();
        fn rid_body_route(frames: *const u32, count: c_uint) -> c_int =
            routes_resolve::body_route(frames_of(frames, count)) as c_int;
        fn rid_ui_element_pins() -> c_int = flag(pins_verify::ui_element_pins());
        fn rid_site_route(frames: *const u32, count: c_uint, probe: c_int) -> c_uint =
            routes_resolve::site_route(frames_of(frames, count), probe != 0);
        fn rid_route_of(frames: *const u32, count: c_uint) -> c_uint = routes_resolve::route_of(frames_of(frames, count));
        fn rid_assign_original() -> Option<extern "C" fn(Opaque) -> u64> = Some(routes_resolve::assign_original());
        fn rid_local_assign(list: *mut LocalList, object: Opaque) -> u64 = lists_apply::assign(list_of(list), object);
        fn rid_assign_ui(object: Opaque) -> u64 = lists_apply::assign_ui(object);
        fn rid_assign_view(object: Opaque) -> u64 = lists_apply::assign_view(object);
        fn rid_caller_hash(frames: *const u32, phase: c_uint, thread: c_uint, route: c_uint, cue: CText) -> u64 =
            callers_count::caller_hash(key_frames(frames), phase, thread, route, cue_text(cue));
        fn rid_caller_add_cue(frames: *const u32, phase: c_uint, thread: c_uint, route: c_uint, cue: CText) = {
            callers_count::caller_add(key_frames(frames), phase, thread, route, cue_text(cue));
        };
        fn rid_cue_of_static(cue: *const u8, out: *mut c_char) =
            names_read::cue_of_static(Address::new(cue as usize), name_out(out));
        fn rid_cue_name(out: *mut c_char) = names_read::cue_name(name_out(out));
        fn rid_ai_of_script(script: *const u8, out: *mut c_char) =
            names_read::ai_of_script(Address::new(script as usize), name_out(out));
        fn rid_caller_add(frames: *const u32, phase: c_uint, thread: c_uint, route: c_uint) = {
            callers_count::caller_add(key_frames(frames), phase, thread, route, None);
        };
        fn rid_is_ai(frames: *const u32, count: c_uint) -> c_int = flag(names_read::is_ai(frames_of(frames, count)));
        fn rid_note_caller(frames: *const u32, count: c_uint, route: c_uint, thread: c_uint) = {
            callers_count::note_caller(frames_of(frames, count), route, thread, None);
        };
        fn rid_row_note(hash: u64, thread: c_uint, route: c_uint, id: u64) = rows_log::row_note(hash, thread, route, id);
        fn rid_rows_arm() -> c_int = flag(session_arm::rows_arm());
        fn rid_row(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            status_write::tick_row(index, &mut Row::begin_c(out, capacity));
        fn rid_remove_row(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            status_write::remove_row(index, &mut Row::begin_c(out, capacity));
        fn rid_ai_name(out: *mut c_char) = names_read::ai_name(name_out(out));
        fn rid_frames_of(caller: Opaque, frames: *mut u32) -> c_uint =
            frames_read::frames_of(Address::new(caller.value()), slice_mut(frames, STACK).try_into().expect("frames"))
                as c_uint;
        fn rid_row_close(tick: u64, next: u64) = rows_log::row_close(tick, next);
        fn rid_note_caller_cue(frames: *const u32, count: c_uint, route: c_uint, thread: c_uint, cue: CText) -> u64 =
            callers_count::note_caller(frames_of(frames, count), route, thread, cue_text(cue));
        fn rid_is_cue(frames: *const u32, count: c_uint) -> c_int = flag(names_read::is_cue(frames_of(frames, count)));
        fn rid_assign(object: Opaque, caller: Opaque) -> u64 = assign_apply::assign(object, Address::new(caller.value()));
        fn rid_map_fold() = seal_verify::map_fold();
        fn rid_walk(map: Address) -> c_int = flag(seal_verify::walk(map));
        fn rrc_key(slot: u32, generation: u32) -> u64 = recycle::key(slot, generation);
        fn rrc_group(key: u64, round: u32) -> c_uint = recycle::group(key, round);
        fn rrc_check(key: u64) -> u64 = recycle::check(key);
        fn rrc_cell_of(key: u64, third: c_uint) -> c_uint = recycle::cell(key, third);
        fn rrc_mature(first: u32, wait: u32, round: u32) -> c_int = flag(recycle::mature(first, wait, round));
        fn rrc_share(key: u64, round: u32, level: u32) -> c_int = flag(recycle::share(key, round, level));
        fn rrc_due(tick: u64, hold: u64, joining: c_int) -> c_int = flag(recycle::due(tick, hold, joining != 0));
        fn rid_limit_set(after: u32) -> c_int = flag(usage::set_limit(after));
        fn rid_limit_seal(head: u32) = usage::seal(head);
        fn rid_free_note(map: Address, slot: u32) = usage::note(map, slot);
        fn rid_free_close(tick: u64) = usage::close(tick);
        fn rid_seal() -> c_int = flag(seal_verify::seal());
        fn rid_frame(tick: u64) -> c_int = flag(boundary_verify::frame(tick));
        fn rid_restore() = patch_restore::restore();
        fn rid_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn rid_map_row(out: *mut c_char, capacity: usize) -> c_int =
            if STATE.sealed.get() == 0 { 0 } else { row(out, capacity, status_write::map_row) };
        fn rid_caller_row(index: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            match status_write::caller_find(index) {
                Some((found, late)) => row(out, capacity, |row| status_write::caller_fields(row, &found, late)),
                None => 0,
            };
    }
    lua {
        lua_saved_identity = lua_export::saved_identity;
        lua_runtime_ids = lua_export::runtime_ids;
        lua_runtime_ids_limit = lua_export::runtime_ids_limit;
        lua_runtime_ids_local = lua_export::runtime_ids_local;
        lua_runtime_ids_ui_elements = lua_export::runtime_ids_ui_elements;
        lua_runtime_ids_ui_elements_status = lua_export::runtime_ids_ui_elements_status;
        lua_runtime_ids_status = lua_export::runtime_ids_status;
        lua_runtime_ids_word = lua_export::runtime_ids_word;
        lua_runtime_ids_map_row = lua_export::runtime_ids_map_row;
        lua_runtime_ids_caller_row = lua_export::runtime_ids_caller_row;
        lua_runtime_ids_rows = lua_export::runtime_ids_rows;
        lua_runtime_ids_row = lua_export::runtime_ids_row;
        lua_runtime_ids_removes = lua_export::runtime_ids_removes;
        lua_runtime_ids_remove_row = lua_export::runtime_ids_remove_row;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn stats_active() -> c_int = "stats.active != 0";
        fn stats_issued() -> u64 = "(uint64_t)stats.issued";
        fn boot_mode() -> c_int = "boot_mode != 0";
        fn boot_phase() -> c_int = "boot_phase != 0";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn main_thread() -> c_ulong = "main_thread";
        fn world_identity_installed() -> c_int = "world_identity_installed != 0";
        fn world_identities_present() -> c_int = "world_identities != NULL";
        fn world_identity_capacity() -> c_uint = "WORLD_IDENTITY_CAPACITY";
        fn world_identity_runtime(i: c_uint) -> u64 = "world_identities[i].runtime";
        fn world_identity_saved(i: c_uint) -> u64 = "world_identities[i].saved";
        fn world_identity_lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn created_installed() -> c_int = "created_installed != 0";
        fn created_live_present() -> c_int = "created_live != NULL";
        fn created_live_count() -> c_uint = "created_live_count";
        fn created_live_created(i: c_uint) -> u64 = "created_live[i].created";
        fn created_live_runtime(i: c_uint) -> u64 = "created_live[i].runtime";
        fn created_thread_class() -> c_uint = "created_thread_class()";
        fn created_assign_execute(assign: Option<extern "C" fn(Opaque) -> u64>, object: Opaque) -> u64 =
            "created_assign_execute(assign, object)";
        fn join_ids_route(shared: Option<extern "C" fn(Opaque) -> u64>, caller: u32) -> Option<extern "C" fn(Opaque) -> u64> =
            "join_ids_route(shared, caller)";
        fn join_ids_built() -> c_int = "join_ids_built";
        fn join_ids_list() -> *const LocalList = "&join_ids_list";
        fn rid_load_effect_depth() -> c_uint = "rid_load_effect_depth";
        fn pres_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn uirep_dispatch_depth() -> c_long = "InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0)";
        fn glocal_route_of(frames: *const u32, count: c_uint) -> c_uint = "glocal_route_of(frames, count)";
        fn guidance_frame() -> c_int = "glocal_frame()";
        fn guidance_stage() -> CText = "glocal_stage";
        fn unwind_compare_on() -> c_long = "InterlockedCompareExchange(&unwind_compare_on, 0, 0)";
        fn compare_note(longer: c_int, old_answer: u32, new_answer: u32) =
            "unwind_compare_note(UNWIND_TEST_RID, longer, old_answer, new_answer, stats.issued)";
        fn recycle_note(map: Address, slot: u32) = "rrc_note(rrc, map, slot)";
        fn recycle_frame(map: Address, tick: u64) -> c_int = "rrc_frame(rrc, map, tick)";
        fn recycle_stage() -> CText = "rrc->stage";
        fn recycle_on() -> c_int = "rrc->on";
        fn recycle_round() -> u32 = "rrc->round";
        fn recycle_sending() -> c_int = "rrc->phase == RRC_SENDING";
        fn recycle_decided() -> c_int = "rrc->phase == RRC_DECIDED";
        fn recycle_released() -> u64 = "rrc->released";
        fn recycle_pending() -> u32 = "rrc->pool_n";
        fn recycle_kept() -> u64 = "rrc->kept";
        fn recycle_failed() -> u64 = "rrc->groups_failed";
        fn lockstep_mix(value: u64) -> u64 = "lockstep_mix(value)";
        fn frame_register(return_rva: u32, which: c_int) -> Opaque = "rid_frame_register(return_rva, which)";
        fn frame_register_at(want_rva: u32, which: c_int, value: &mut u64) -> c_int =
            "({ CONTEXT c; const int found = rid_frame_at((DWORD64)(uintptr_t)(X4P(want_rva)), &c); if (found) { *value = which == 2 ? c.Rdi : which ? c.R15 : c.Rsi; } found; })";
        fn swap(expected: u64, value: u64) -> c_int = "rid_swap(expected, value)";
        fn install() -> c_int = "rid_install()";
        fn block_zero(block: Opaque, bytes: usize) = "(void)memset(block, 0, bytes)";
    }
    constants {
        RID_OFF = MODE_OFF;
        RID_OBSERVE = MODE_OBSERVE;
        RID_SET = MODE_SET;
        RID_ROUTE_SHARED = ROUTE_SHARED;
        RID_ROUTE_UI = ROUTE_UI;
        RID_JUNCTION_RVA = x4_needs::JUNCTION;
        RID_LOAD_STACK_RVA = x4_needs::LOAD_STACK;
        RID_MAP_ROUTE_LO = x4_needs::ROUTE_LO;
        RID_MAP_ROUTE_HI = x4_needs::ROUTE_HI;
        RID_COURSE_ROUTE_RET = x4_needs::COURSE_RETURN;
        RID_ROUTE_VIEW = ROUTE_VIEW;
        RID_ROUTES = ROUTE_COUNT;
        RID_MAP = universe_id::global::MAP.rva;
        RID_REMOVE_ENTRY = id_registry::proposed::function::REMOVE.rva;
        RID_REMOVE_THUNK = REMOVE_SLOT_OFFSET;
        CREATED_THUNK = CREATED_SLOT_OFFSET;
        RID_F_INSERTS = id_registry::proposed::INSERTS;
        RID_F_LIVE = id_registry::proposed::LIVE;
        RID_F_FREE = id_registry::proposed::FREE;
        RID_F_GENERATION = id_registry::proposed::HIGHEST_GENERATION;
        RID_F_HEAD = id_registry::proposed::HEAD;
        RID_F_TAIL = id_registry::proposed::TAIL;
        RID_F_BLOCKS = id_registry::proposed::BANKS;
        RID_F_BLOCK1 = id_registry::proposed::SECOND_BANK;
        RID_STOP_REASON = STOP_REASON;
        RID_DEFAULT_BASE = DEFAULT_BASE;
        RID_BASE_MAX = BASE_MAX;
        RID_BLOCK_LAST = BLOCK_LAST;
        RID_FREE_MIN = id_registry::proposed::FREE_THRESHOLD;
        RID_CALLERS = CALLERS;
        RID_CALLERS_LATE = CALLERS_LATE;
        RID_FRAMES = FRAMES;
        RID_STACK = STACK;
        RID_BUCKETS = BUCKETS;
        RID_BLOCK_BYTES = id_registry::proposed::UNIVERSE_ID_BLOCK_BYTES;
        RID_BLOCK_LIMIT = BLOCK_LIMIT;
        RID_ALLOCATE = memory::function::ALLOCATE.rva;
        RID_LOCAL_UI_BLOCK = LOCAL_UI_BLOCK;
        RID_LOCAL_VIEW_BLOCK = LOCAL_VIEW_BLOCK;
        RID_LOCAL_MIN = LOCAL_MIN;
        RID_CUE = CUE;
        RID_CUE_SANE = CUE_SANE;
        RID_CUE_HANDLER = script_event_handler::proposed::rva::ASSIGN_RETURN;
        RID_CUE_CREATE = md_cue::proposed::CREATE_INSTANCE_HANDLER_RETURN;
        RID_CUE_NAME = md_cue::proposed::NAME;
        RID_AI_CREATE = ai_script_context::proposed::CONSTRUCT_HANDLER_RETURN;
        RID_AI_NAME = ai_script::NAME;
        RID_JOIN_BLOCK = JOIN_BLOCK;
        RID_SITES = SITE_COUNT;
        RID_LOCAL_BODIES = BODY_COUNT;
        RID_REMOVE_RING = REMOVE_RING;
        RID_ROW_KEYS = ROW_KEYS;
        RID_ROW_RING = ROW_RING;
        RID_ROW_ENDS = ROW_ENDS;
        RID_SETATT_HANDLER_RET = component::proposed::SET_ATTENTION_HANDLER_RETURN;
        RID_UI_ELEMENT_VT = ui_element::global::VTABLE.rva;
        RID_BODY_RET_A = destructible::proposed::CREATE_BODIES_FIRST_RETURN;
        RID_BODY_RET_B = destructible::proposed::CREATE_BODIES_SECOND_RETURN;
        RID_BODY_PENDING = BODY_PENDING;
    }
    layouts {
        type rid_counts_t = Counts { inserts: inserts, live: live, free: free, head: head, tail: tail,
            generation: generation };
        type rid_fields_t = Fields { head: head, tail: tail, free: free };
        type rid_local_t = LocalList { allocs: allocs, frees: frees, head: head, tail: tail, free: free };
        type rid_caller_t = Caller { hash: hash, count: count, frames: frames, phase: phase, thread: thread,
            route: route, cue: cue };
        type rid_row_t = TickRow { tick: tick, next: next, seq: seq, sum: sum, count: count, first: first, last: last,
            keys: keys, other: other, threads: threads, key: key, key_count: key_count, head: head, tail: tail };
        type rid_site_t = SiteRow { lo: lo, hi: hi, target: target, route: route, ui_move: ui_move };
        type rid_body_t = BodyPin { rva: rva, size: size, sha: sha };
    }
    c_includes {
        "determinism/creation/runtime_ids/c_kept_patch.h";
        "determinism/creation/guidance_local.h";
        "determinism/creation/runtime_ids/c_kept.h";
        "determinism/creation/runtime_ids/recycle.h";
    }
}
