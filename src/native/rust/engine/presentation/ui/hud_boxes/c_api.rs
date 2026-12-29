//! What the C unit sees of HUD boxes while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: player_colours' Lua API table (pcol_lua) and arming, the module's own C-owned Lua API table (hbox_lua,
//! c_shared.h) and its resolve (c_kept.h), ui_frames' UI object, render_frames' clock and frame flag, the UI reload
//! hold, the gate's step counter and guarded read, the status registry.
use core::ffi::{c_char, c_int};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{
    anark_controller, anark_element, anark_lua, anark_node, anark_scene, camera, gameface, scene_manager,
    ui_controller, universe,
};
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    CHUNK_BYTES, DEBUG_BYTES, ERROR_KEPT, Functions, LUA_TFUNCTION, LUA_TNUMBER, LUA_TTABLE, NO_REF,
    REGISTRY, RESULTS, SCENES_MAX, STATE_HEAD,
};
use super::{boxes_arm, boxes_inject, frame_apply, lua_export, scene_find, sentinel_keep, status_write};

/// The Lua status method's buffer (`char out[2048]`).
pub const STATUS_BYTES: usize = 2048;

/// A Lua C function the module hands to X4's runtime (the sentinel's __gc, the cpcall body).
pub type LuaFunction = extern "C" fn(*mut lua_State) -> c_int;

/// The sentinel's __gc under its C name (tests compare the metatable's entry with it).
pub fn sentinel_gc_function() -> LuaFunction {
    c_functions::hbox_sentinel_gc
}

/// The sentinel's maker under its C name, for lua_cpcall.
pub fn sentinel_make_function() -> LuaFunction {
    c_functions::hbox_sentinel_make
}

/// The calling function of `state` (level 1) pushed by lua_getstack + lua_getinfo("f") on a zeroed record; false
/// when either refuses (C's memset, getstack, getinfo on pcol_debug).
pub fn caller_push(state: Opaque) -> bool {
    let mut record = [0u64; DEBUG_BYTES / 8];
    lua_caller(state, Address::new(record.as_mut_ptr() as usize)) != 0
}

/// Lua's message on top of `state`'s stack: its bytes (at most 80, up to a NUL), or None when tolstring is not
/// resolved or answers NULL (C: the length stays 0 then).
pub fn lua_message<'a>(state: Opaque) -> Option<&'a [u8]> {
    if lua_tolstring_ready() == 0 {
        return None;
    }
    let mut length = 0usize;
    let text = lua_tolstring(state, -1, &mut length);
    cstr_bounded(text.as_ptr(), length.min(ERROR_KEPT))
}

/// luaL_loadbuffer of the kept chunk under its chunk name (C's call with hbox_chunk and hbox_chunk_size).
pub fn chunk_load(state: Opaque) -> c_int {
    let chunk = STATE.chunk.as_ptr().cast::<c_char>().cast_const();
    lua_loadbuffer(state, chunk, STATE.chunk_size.get(), CText::of(c"=x4lan_hud_boxes"))
}

/// The gate has verified and mapped X4 (C's `image != NULL`; a C test's stand-in counts).
pub fn image_mapped() -> bool {
    !x4::image::base().is_null()
}

/// A pointer at `at` by the probe's guarded sample read (core/gate.c); None when unreadable.
pub fn sample_address(at: Address) -> Option<Address> {
    let mut value = Address::NULL;
    (sample_read_address(at, &mut value) != 0).then_some(value)
}

/// Eight bytes at `at` by the guarded sample read; None when unreadable.
pub fn sample_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    (sample_read_u64(at, &mut value) != 0).then_some(value)
}

/// One byte at `at` by the guarded sample read; None when unreadable.
pub fn sample_byte(at: Address) -> Option<u8> {
    let mut value = 0u8;
    (sample_read_byte(at, &mut value) != 0).then_some(value)
}

/// Two floats at `at` by the guarded sample read; None when unreadable.
pub fn sample_xy(at: Address) -> Option<[f32; 2]> {
    let mut value = [0f32; 2];
    (sample_read_xy(at, &mut value) != 0).then_some(value)
}

/// render_frames' extra-frame flag (C's `InterlockedCompareExchange(&rf_frame_open, 0, 0)`).
pub fn frame_open() -> bool {
    frame_open_read() != 0
}

/// X4's scene update of `scene` through the function table (C calls it unchecked).
pub fn scene_update(scene: Address) {
    STATE.functions.get().update.expect("hbox_fn.update")(Opaque::of_value(scene.value()));
}

/// The camera's pre-pass on `camera` through the function table (C calls it unchecked).
pub fn camera_prepass(camera: Address) {
    STATE.functions.get().blocks.expect("hbox_fn.blocks")(Opaque::of_value(camera.value()));
}

/// The scene update's address in the function table (0 none), as the scene's vtable slot must hold it.
pub fn scene_update_address() -> usize {
    STATE.functions.get().update.map_or(0, |update| update as usize)
}

/// The function table filled from X4's pinned functions (C's hbox_pins).
pub fn functions_fill() {
    STATE.functions.set(Functions {
        update: Some(anark_scene::proposed::pin::UPDATE_START.as_c_fn()),
        blocks: Some(camera::proposed::pin::PREPASS_WHOLE.as_c_fn()),
    });
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row_length(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"hud_boxes_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

x4::c_api! {
    module "presentation/ui/hud_boxes" prefix x4hbox;
    state {
        hbox_armed: c_int = STATE.armed;
        hbox_off: c_int = STATE.off;
        hbox_ref: c_int = STATE.reference;
        hbox_L: Opaque = STATE.lua;
        hbox_generation: u64 = STATE.generation;
        hbox_closed: u64 = STATE.closed;
        hbox_gone: u64 = STATE.gone;
        hbox_seen_tick: u64 = STATE.seen_tick;
        hbox_injected: u64 = STATE.injected;
        hbox_notes: u64 = STATE.notes;
        hbox_frames: u64 = STATE.frames;
        hbox_calls: u64 = STATE.calls;
        hbox_thread: u64 = STATE.thread;
        hbox_stale: u64 = STATE.stale;
        hbox_unheld: u64 = STATE.unheld;
        hbox_moved: u64 = STATE.moved;
        hbox_moves_big: u64 = STATE.moves_big;
        hbox_sum: f64 = STATE.sum;
        hbox_max: f64 = STATE.max;
        hbox_last_max: f64 = STATE.last_max;
        hbox_jitter_sq: f64 = STATE.jitter_sq;
        hbox_jitter_max: f64 = STATE.jitter_max;
        hbox_jitter_n: u64 = STATE.jitter_n;
        hbox_links_up: u64 = STATE.links_up;
        hbox_links_down: u64 = STATE.links_down;
        hbox_links_back: u64 = STATE.links_back;
        hbox_fn: Functions = STATE.functions;
        hbox_scene_override: Option<extern "C" fn(Opaque) -> Address> = STATE.scene_override;
        hbox_pins_checked: c_int = STATE.pins_checked;
        hbox_step_valid: c_int = STATE.step_valid;
        hbox_commits: u64 = STATE.commits;
        hbox_commit_us_sum: u64 = STATE.commit_us_sum;
        hbox_commit_us_max: u64 = STATE.commit_us_max;
        hbox_no_scene: u64 = STATE.no_scene;
        hbox_blocks_n: u64 = STATE.blocks_n;
        hbox_gap_n: u64 = STATE.gap_n;
        hbox_gap_big: u64 = STATE.gap_big;
        hbox_drawn_n: u64 = STATE.drawn_n;
        hbox_gap_sum: f64 = STATE.gap_sum;
        hbox_gap_max: f64 = STATE.gap_max;
        hbox_drawn_sum: f64 = STATE.drawn_sum;
        hbox_drawn_max: f64 = STATE.drawn_max;
        hbox_step_element: Opaque = STATE.step_element;
        hbox_step_xy: [f32; 2] = STATE.step_xy;
        hbox_chunk: [c_char; 8192] = STATE.chunk;
        hbox_chunk_size: usize = STATE.chunk_size;
        hbox_why: CText = STATE.why;
        hbox_error: [c_char; 96] = STATE.error;
    }
    functions {
        #[hook] fn hbox_sentinel_gc(state: *mut lua_State) -> c_int =
            sentinel_keep::forget(Opaque::of_value(state as usize));
        #[hook] fn hbox_sentinel_make(state: *mut lua_State) -> c_int =
            sentinel_keep::make(Opaque::of_value(state as usize));
        fn hbox_note(state: *mut lua_State) = boxes_inject::note(Opaque::of_value(state as usize));
        fn hbox_frame() = frame_apply::frame();
        fn hbox_pins() -> c_int = flag(scene_find::pins());
        fn hbox_arm(chunk: *const c_char, size: usize, why: *mut *const c_char) -> c_int = {
            let chunk = if chunk.is_null() || size == 0 || size >= CHUNK_BYTES {
                None
            } else {
                Some(refer_slice(chunk.cast::<u8>(), size))
            };
            let (ok, reason) = boxes_arm::arm(chunk);
            put(why, reason.as_ptr());
            flag(ok)
        };
        fn hbox_restore() = boxes_arm::restore();
        fn hbox_status(out: *mut c_char, cap: usize) -> c_int = row_length(out, cap, status_write::status);
    }
    lua {
        lua_hud_boxes = lua_export::hud_boxes;
        lua_hud_boxes_status = lua_export::hud_boxes_status;
    }
    imports {
        fn colours_armed() -> c_int = "pcol_armed";
        fn colours_elapsed_installed() -> c_int = "pcol_elapsed_installed";
        fn colours_lua_api() -> c_int = "pcol_lua_api()";
        fn boxes_lua_api() -> c_int = "hbox_lua_api()";
        fn lua_api_ready() -> c_int = "pcol_lua.gettop != NULL";
        fn boxes_api_ready() -> c_int = "hbox_lua.getupvalue != NULL";
        fn lua_tolstring_ready() -> c_int = "pcol_lua.tolstring != NULL";
        fn lua_gettop(state: Opaque) -> c_int = "pcol_lua.gettop(state)";
        fn lua_settop(state: Opaque, index: c_int) = "pcol_lua.settop(state, index)";
        fn lua_caller(state: Opaque, record: Address) -> c_int =
            "pcol_lua.getstack(state, 1, (pcol_debug *)record) && pcol_lua.getinfo(state, \"f\", (pcol_debug *)record)";
        fn lua_getfenv(state: Opaque, index: c_int) = "pcol_lua.getfenv(state, index)";
        fn lua_setfenv(state: Opaque, index: c_int) -> c_int = "pcol_lua.setfenv(state, index)";
        fn lua_getfield(state: Opaque, index: c_int, key: CText) = "pcol_lua.getfield(state, index, key)";
        fn lua_type(state: Opaque, index: c_int) -> c_int = "pcol_lua.type(state, index)";
        fn lua_pushvalue(state: Opaque, index: c_int) = "pcol_lua.pushvalue(state, index)";
        fn lua_rawgeti(state: Opaque, index: c_int, n: c_int) = "pcol_lua.rawgeti(state, index, n)";
        fn lua_loadbuffer(state: Opaque, chunk: *const c_char, size: usize, name: CText) -> c_int =
            "pcol_lua.loadbuffer(state, chunk, size, name)";
        fn lua_pcall(state: Opaque, arguments: c_int, results: c_int, handler: c_int) -> c_int =
            "pcol_lua.pcall(state, arguments, results, handler)";
        fn lua_tolstring(state: Opaque, index: c_int, length: &mut usize) -> CText =
            "pcol_lua.tolstring(state, index, length)";
        fn lua_getupvalue(state: Opaque, function: c_int, n: c_int) -> CText =
            "hbox_lua.getupvalue(state, function, n)";
        fn lua_setfield(state: Opaque, index: c_int, key: CText) = "hbox_lua.setfield(state, index, key)";
        fn lua_ref(state: Opaque, table: c_int) -> c_int = "hbox_lua.ref(state, table)";
        fn lua_tonumber(state: Opaque, index: c_int) -> f64 = "hbox_lua.tonumber(state, index)";
        fn lua_newuserdata(state: Opaque, size: usize) -> Address = "hbox_lua.newuserdata(state, size)";
        fn lua_createtable(state: Opaque, array: c_int, records: c_int) = "hbox_lua.createtable(state, array, records)";
        fn lua_pushcclosure(state: Opaque, function: Option<extern "C" fn(*mut lua_State) -> c_int>, values: c_int) =
            "hbox_lua.pushcclosure(state, function, values)";
        fn lua_setmetatable(state: Opaque, index: c_int) -> c_int = "hbox_lua.setmetatable(state, index)";
        fn lua_touserdata(state: Opaque, index: c_int) -> Address = "hbox_lua.touserdata(state, index)";
        fn lua_cpcall(state: Opaque, function: Option<extern "C" fn(*mut lua_State) -> c_int>, data: Address) -> c_int =
            "hbox_lua.cpcall(state, function, data)";
        fn issued_tick() -> u64 = "stats.issued";
        fn ui_object() -> Address = "uif_ui_object()";
        fn ui_held() -> c_int = "uirh_patched && stats.issued";
        fn accept_ui() -> c_int = "accept_ui()";
        fn frame_open_read() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn qpc() -> i64 = "rf_qpc()";
        fn qpc_us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn sample_read_address(at: Address, value: &mut Address) -> c_int = "sample_read(at, value, 8)";
        fn sample_read_u64(at: Address, value: &mut u64) -> c_int = "sample_read(at, value, 8)";
        fn sample_read_byte(at: Address, value: &mut u8) -> c_int = "sample_read(at, value, 1)";
        fn sample_read_xy(at: Address, value: &mut [f32; 2]) -> c_int = "sample_read(at, value, 8)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
    }
    constants {
        HBOX_CHUNK_MAX = CHUNK_BYTES;
        HBOX_REGISTRY = REGISTRY;
        HBOX_NOREF = NO_REF;
        HBOX_TFUNCTION = LUA_TFUNCTION;
        PCOL_LUA_TNUMBER = LUA_TNUMBER;
        PCOL_LUA_TTABLE = LUA_TTABLE;
        HBOX_RESULTS = RESULTS;
        HBOX_SCENE_UPDATE = anark_scene::proposed::pin::UPDATE_START.rva;
        HBOX_SCENE_PIN = anark_scene::proposed::pin::UPDATE_START.size;
        HBOX_BLOCKS = camera::proposed::pin::PREPASS_WHOLE.rva;
        HBOX_UI_LOCK = ui_controller::proposed::LOCK;
        HBOX_SCENES_MAX = SCENES_MAX;
        HBOX_NODE_XY = anark_node::proposed::POSITION;
        HBOX_STATE_HEAD = STATE_HEAD;
        HBOX_DEBUG_BYTES = DEBUG_BYTES;
        RDISP_UNIVERSE = universe::global::INSTANCE.rva;
        RDISP_CAMERA = universe::proposed::PLAYER_CAMERA;
        RDISP_CAMERA_BLOCKS = camera::VIEW_BLOCK_CACHE;
    }
    layouts {
        type hbox_functions = Functions { update: update, blocks: blocks };
    }
    c_includes {
        // Kept C part: the Lua API's resolution by name (GetProcAddress into the C-owned hbox_lua, as player_colours).
        "presentation/ui/hud_boxes/c_kept.h";
    }
}

/// The facts the scene walk reads, by their X4 names (anark element node, controller, gameface, manager, Lua
/// registry), kept here so the walk's file names only what it means.
pub mod walk {
    use super::*;

    /// slot 6's object +0x10: the Anark controller.
    pub const CONTROLLER: usize = ui_controller::proposed::VBI_HANDLER_ANARK_CONTROLLER;
    /// The controller's byte: the UI is active.
    pub const ACTIVE: usize = anark_controller::proposed::ACTIVE;
    /// The controller's gameface.
    pub const GAMEFACE: usize = anark_controller::proposed::GAMEFACE;
    /// The gameface's scene manager.
    pub const MANAGER: usize = gameface::proposed::SCENE_MANAGER;
    /// The manager's array of scene pointers.
    pub const SCENES: usize = scene_manager::proposed::SCENES;
    /// The manager's scene count.
    pub const COUNT: usize = scene_manager::proposed::SCENE_COUNT;
    /// A scene's presentation.
    pub const OWNER: usize = anark_scene::PRESENTATION;
    /// The scene's vtable slot that must hold X4's update.
    pub const UPDATE_SLOT: usize = anark_scene::proposed::slot::STEP_CLEAR_DRAW_LISTS_AND_UPDATE.offset();
    /// An element's scene node.
    pub const NODE: usize = anark_element::proposed::NODE;
    /// Lua registry index of Anark's presentation of the state.
    pub const REGISTRY_PRESENTATION: c_int = anark_lua::proposed::REGISTRY_PRESENTATION as c_int;
}
