//! What the C unit sees of UI frames while C code still reads it (tools/dev/rust_shell.py), and the module's calls
//! into X4 and into its neighbours.
use core::ffi::c_void;
use core::sync::atomic::Ordering::SeqCst;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    CAMERAS_MAX, KIND_MID, KIND_RENDER, KIND_STEP, MODE_OBSERVE, MODE_OFF, MODE_ON, STOP_REASON, UI_MARGIN_US,
};
use super::{frame_apply, lua_export, mode_set, pins_verify, status_write, time_compute, ui_apply};
use x4::data;

/// X4's functions the module calls (C's uif_fn; resolved at the first frame, tests put their own in).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// Is any fullscreen menu displayed.
    pub menu_shown: Option<extern "C" fn() -> u8>,
    /// U::HoloMap's Move.
    pub holomap_move: Option<extern "C" fn(*mut c_void)>,
    /// A camera's view bank refill (camera, bank block).
    pub refill: Option<extern "C" fn(*mut c_void, *mut c_void) -> u64>,
}

/// render_midstep's RMID_BEHIND_PCT: the percent under the tick rate that counts as behind.
pub const BEHIND_PCT: u64 = 5;

/// C's `image != NULL`: the gate has verified and mapped X4 (or a C test put its stand-in there).
pub fn image_mapped() -> bool {
    !x4::image::base().is_null()
}

/// C's sample_read of one word at `at` (a guarded copy); None when unreadable.
pub fn sample_word(at: Address) -> Option<u64> {
    let mut value = 0u64;
    let read = sample_read(at, Address::new(core::ptr::from_mut(&mut value) as usize), 8);
    (read != 0).then_some(value)
}

/// C's sample_read of a 4-byte value at `at` into `value` (left as it is when unreadable, as C's).
pub fn sample_u32_into(at: Address, value: &mut u32) -> bool {
    sample_read(at, Address::new(core::ptr::from_mut(value) as usize), 4) != 0
}

/// C's sample_read of `bytes.len()` bytes at `at` into `bytes`.
pub fn sample_bytes(at: Address, bytes: &mut [u8]) -> bool {
    sample_read(at, Address::new(bytes.as_mut_ptr() as usize), bytes.len()) != 0
}

/// X4's 'is any fullscreen menu displayed' through the function table (C calls it unchecked).
pub fn menu_shown() -> u8 {
    STATE.functions.get().menu_shown.expect("uif_fn.menu_shown")()
}

/// U::HoloMap's Move of `holomap` through the function table (C calls it unchecked).
pub fn holomap_move(holomap: Address) {
    STATE.functions.get().holomap_move.expect("uif_fn.holomap_move")(holomap.as_c().cast());
}

/// A camera's view bank refill through the function table (C calls it unchecked; its answer unused).
pub fn refill(camera: Address, bank: Address) {
    STATE.functions.get().refill.expect("uif_fn.refill")(camera.as_c().cast(), bank.as_c().cast());
}

/// The function table filled from X4's pinned functions (C's uif_pins).
pub fn functions_fill() {
    STATE.functions.set(Functions {
        menu_shown: Some(data::ui::proposed::pin::IS_FULLSCREEN_MENU_DISPLAYED.as_c_fn()),
        holomap_move: Some(data::holo_map::proposed::function::MOVE.as_c_fn()),
        refill: Some(data::camera::proposed::function::REFILL_VIEW_BANK.as_c_fn()),
    });
}

/// Whether the function table holds no menu function yet (C's `!uif_fn.menu_shown`).
pub fn functions_empty() -> bool {
    STATE.functions.get().menu_shown.is_none()
}

/// A VBI handler's Move (slot 1 of its vtable): C's `void (*)(void *)`.
pub type VbiMove = extern "C" fn(*mut c_void);

/// The VBI handler Move at a word read from X4 (C's `move`); None for NULL.
pub fn vbi_move_of(entry: u64) -> Option<VbiMove> {
    Address::new(entry as usize).as_c_fn::<VbiMove>()
}

/// Runs a VBI handler Move on `object` (C's `move(object)`).
pub fn vbi_move_run(run: VbiMove, object: Address) {
    run(object.as_c().cast());
}

/// The interlocked read of the module's own uif_extra (C's InterlockedCompareExchange(&uif_extra, 0, 0)).
pub fn extra_read() -> i32 {
    STATE.extra.load(SeqCst)
}

/// The text buffer a map fault's reason is written into (C's uif_why_text), as a text.
pub fn why_text() -> CText {
    CText::from_c(STATE.why_text.as_ptr().cast::<c_char>())
}

x4::c_api! {
    module "presentation/ui/ui_frames" prefix x4uif;
    state {
        uif_mode: c_int = STATE.mode;
        uif_pins_checked: c_int = STATE.pins_checked;
        uif_map_off: c_int = STATE.map_off;
        uif_extra: Volatile<c_long> = STATE.extra;
        uif_stage: CText = STATE.stage;
        uif_why: CText = STATE.why;
        uif_frames: u64 = STATE.frames;
        uif_passes: u64 = STATE.passes;
        uif_skip_menu: u64 = STATE.skip_menu;
        uif_skip_join: u64 = STATE.skip_join;
        uif_skip_ui: u64 = STATE.skip_ui;
        uif_skip_state: u64 = STATE.skip_state;
        uif_ui_calls: u64 = STATE.ui_calls;
        uif_ui_us_sum: u64 = STATE.ui_us_sum;
        uif_ui_us_max: u64 = STATE.ui_us_max;
        uif_skip_budget: u64 = STATE.skip_budget;
        uif_ui_est_us: u64 = STATE.ui_est_us;
        uif_mid_ui: u64 = STATE.mid_ui;
        uif_render_ui: u64 = STATE.render_ui;
        uif_maps: u64 = STATE.maps;
        uif_map_skips: u64 = STATE.map_skips;
        uif_refills: u64 = STATE.refills;
        uif_map_faults: u64 = STATE.map_faults;
        uif_map_us_sum: u64 = STATE.map_us_sum;
        uif_rng_steps: u64 = STATE.rng_steps;
        uif_rng_unknown: u64 = STATE.rng_unknown;
        uif_menu_steps: u64 = STATE.menu_steps;
        uif_nested: u64 = STATE.nested;
        uif_map_frames: [u64; 3] = STATE.map_frames;
        uif_map_moved: [u64; 3] = STATE.map_moved;
        uif_age_sum_us: [u64; 3] = STATE.age_sum_us;
        uif_age_max_us: [u64; 3] = STATE.age_max_us;
        uif_win_frames: u64 = STATE.win_frames;
        uif_win_moved: u64 = STATE.win_moved;
        uif_win_ui: u64 = STATE.win_ui;
        uif_win_age_sum_us: u64 = STATE.win_age_sum_us;
        uif_win_start: i64 = STATE.win_start;
        uif_step_at: i64 = STATE.step_at;
        uif_map_at: i64 = STATE.map_at;
        uif_seen_camera: Address = STATE.seen_camera;
        uif_seen_valid: c_int = STATE.seen_valid;
        uif_fn: Functions = STATE.functions;
    }
    functions {
        fn uif_configure(mode: c_int, started: c_int) -> c_int = flag(mode_set::configure(mode, started != 0));
        fn uif_frame(word: *mut Volatile<u64>) = frame_apply::frame(Word::from_c(word));
        fn uif_step_note() = mode_set::step_note();
        fn uif_restore() = mode_set::restore();
        fn uif_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn uif_pins() -> c_int = flag(pins_verify::pins());
        fn uif_virtual(last: f64, real: f64, base: f64, s: f64, step: f64, before: *mut f64, after: *mut f64)
            -> c_int = {
            match time_compute::virtual_time(last, real, base, s, step) {
                Some((at_before, at_after)) => {
                    Word::from_c(before).expect("before").set(at_before);
                    Word::from_c(after).expect("after").set(at_after);
                    1
                }
                None => 0,
            }
        };
        fn uif_ui_fits(busy_us: u64, mid_us: u64, ui_us: u64, tick_us: u64, window_mean_us: u64) -> c_int =
            flag(time_compute::ui_fits(busy_us, mid_us, ui_us, tick_us, window_mean_us));
        fn uif_ui_object() -> *mut void = ui_apply::ui_object().as_c().cast();
        fn uif_ui_pass(object: *mut void) = ui_apply::ui_pass(Address::new(object as usize));
    }
    lua {
        lua_ui_frames = lua_export::ui_frames;
        lua_ui_frames_status = lua_export::ui_frames_status;
        lua_ui_frames_extra = lua_export::ui_frames_extra;
    }
    imports {
        fn sample_read(source: Address, dest: Address, bytes: usize) -> c_int = "sample_read(source, dest, bytes)";
        fn render_fps() -> c_uint = "rf_fps";
        fn frame_open() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn midstep_open() -> c_long = "InterlockedCompareExchange(&rmid_open, 0, 0)";
        fn qpc() -> i64 = "rf_qpc()";
        fn us_of(ticks: i64) -> u64 = "rf_us(ticks)";
        fn render_masked() -> c_int = "rf_masked";
        fn render_table() -> Address = "rf_table";
        fn render_saved(slot: c_uint) -> Address = "(unsigned char *)rf_saved[slot]";
        fn slot10_render_us() -> u64 = "rf_slot10_r_us";
        fn midstep_s() -> f64 = "rmid_s";
        fn midstep_busy_us() -> i64 = "InterlockedCompareExchange64(&rmid_busy_us, 0, 0)";
        fn midstep_window_mean_us() -> i64 = "InterlockedCompareExchange64(&rmid_window_mean_us, 0, 0)";
        fn display_offset() -> f64 = "rdisp_time_offset()";
        fn rng_split() -> c_int = "render_rng_mode == RENDER_RNG_SPLIT";
        fn rng_state() -> u64 = "render_rng_state";
        fn rng_state_set(value: u64) -> u64 = "(render_rng_state = value)";
        fn rng_distance(from: u64, to: u64) -> u64 = "render_rng_distance(from, to)";
        fn scope_thread() -> u32 = "rid_scope_thread";
        fn scope_thread_set(thread: u32) -> u32 = "(rid_scope_thread = thread)";
        fn scope_open(open: c_int) = "rid_scope(open)";
        fn active() -> u32 = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn finish(reason: c_uint) = "finish(reason)";
        fn catching_up() -> c_int = "join_catching_up()";
        fn stall_drawn() -> c_int = "stall_frame.draw";
        fn stall_configure(notice: c_int, echo: c_int) = "stall_configure(notice, echo)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn used() -> c_int = "used";
    }
    constants {
        UIF_OFF = MODE_OFF;
        UIF_ON = MODE_ON;
        UIF_OBSERVE = MODE_OBSERVE;
        UIF_STEP = KIND_STEP;
        UIF_RENDER = KIND_RENDER;
        UIF_MID = KIND_MID;
        UIF_STOP_REASON = STOP_REASON;
        UIF_CAMERAS_MAX = CAMERAS_MAX;
        UIF_UI_MARGIN_US = UI_MARGIN_US;
        RMID_BEHIND_PCT = BEHIND_PCT;
        UIF_MENU_SHOWN = data::ui::proposed::pin::IS_FULLSCREEN_MENU_DISPLAYED.rva;
        UIF_MENU_SHOWN_SIZE = data::ui::proposed::pin::IS_FULLSCREEN_MENU_DISPLAYED.size;
        UIF_HOLOMAP_MOVE = data::holo_map::proposed::function::MOVE.rva;
        UIF_HOLOMAP_MOVE_SIZE = data::holo_map::proposed::function::MOVE.size;
        UIF_REFILL = data::camera::proposed::function::REFILL_VIEW_BANK.rva;
        UIF_REFILL_SIZE = data::camera::proposed::function::REFILL_VIEW_BANK.size;
        UIF_HOLOMAP_VT = data::holo_map::global::HOLOMAP_VTABLE.rva;
        UIF_HOLOMAP_SLOT = data::component::slot::MOVE.0;
        UIF_MAP_CONTROLLER_VT = data::holo_map_camera_movement_controller::global::HOLOMAP_CAMERA_CONTROLLER_VTABLE.rva;
        UIF_UI_VT = data::ui_controller::global::VBI_HANDLER_VTABLE.rva;
        UIF_UI_SLOT = data::vbi_table::proposed::SLOT_UI;
        UIF_CONTROLLER = data::camera::MOVEMENT_CONTROLLER;
        UIF_HOLOMAP = data::holo_map_camera_movement_controller::HOLOMAP_CAMERA_CONTROLLER_HOLOMAP;
        UIF_BEHAVIOR = data::holo_map::HOLOMAP_BEHAVIOR;
        UIF_LAST = data::holo_map::HOLOMAP_LAST_MOVE_TIME;
        UIF_UNIVERSE = data::universe::global::INSTANCE.rva;
        UIF_CAMERAS = data::universe::CAMERAS;
        UIF_CAMERA_COUNT = data::universe::proposed::CAMERA_COUNT.offset;
        UIF_BANK = data::camera::VIEW_BANKS;
        UIF_BANK_STRIDE = data::camera::proposed::VIEW_BANK_BYTES;
        UIF_BANK_ENTRIES = data::camera_view_bank::proposed::ENTRIES;
        UIF_BANK_CAPACITY = data::camera_view_bank::proposed::CAPACITY;
        UIF_BANK_COUNT = data::camera_view_bank::proposed::COUNT;
        UIF_BANK_INLINE = data::view_entry_vector::proposed::INLINE_CAPACITY;
        UIF_ENTRY = data::view_entry_vector::proposed::ENTRY_SIZE;
        UIF_VIEW_INDEX = data::component::global::VIEW_CACHE_LATEST_INDEX.rva;
        UIF_IMAGE_SIZE = data::image::rva::END;
        REAL_RVA = data::timer::global::REAL_TIME.rva;
        TABLE_RVA = data::vbi_table::global::INSTANCE.rva;
    }
    layouts {
        type uif_functions = Functions { menu_shown: menu_shown, holomap_move: holomap_move, refill: refill };
    }
}
