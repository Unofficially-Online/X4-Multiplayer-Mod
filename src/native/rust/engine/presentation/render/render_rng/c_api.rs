//! What the C unit sees of the render RNG while C code still reads it (tools/dev/rust_shell.py): the state the tests,
//! the gate and the display modules read and write, the entry points, the slot-10 hook; and the module's C
//! neighbours: every display module the wrapper enters and leaves, pilot_present's scoped call, ui_frames' extra
//! frame, render_frames' slot time.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{camera, game_client, game_render, universe_id};
use x4::hook::Code;
use x4::{Address, CText};

use crate::perf::particles_beside;
use crate::perf::pipe_line::line;
use crate::presentation::ui::replay::ui_replay::ui_thread;

use super::state::{IN_SLOT, STATE};
use super::types::{DOMAIN, Mode, STEP_BOUND};
use super::{
    entry_install, entry_verify, lua_export, pins_verify, renders_set, session_arm, status_write, steps_count,
};

/// X4's render step (GameRender's Move, VBI slot 10; C's render_rng_fn).
pub type MoveFn = extern "C" fn(Opaque);

/// Our hook's code (what X4's entry holds while ours; C's `(void *)render_rng_move`).
pub fn move_wrapped_code() -> Address {
    Code::of::<MoveFn>(c_functions::render_rng_move).address()
}

/// X4's slot 10 begins with `picture`, so whatever a picture must find done can be waited for there.
pub(crate) fn picture_is_ours() -> bool {
    STATE.active.load(x4::Ordering::Acquire) != 0 && STATE.installed.get() != 0
}

/// The ordinary slot is the last possible rendezvous for this step's UI helper.
fn picture(object: Opaque) {
    line::before_picture();
    particles_beside::before_picture();
    if ui_thread::enabled() {
        let ready = picture_is_ours();
        ui_thread::picture(object.value(), move_wrapped_code(), ready, || renders_set::move_wrapped(object));
    } else {
        renders_set::move_wrapped(object);
    }
    line::after_picture();
}

/// Slot 10 inside the presentation scope (pilot_present's pres_render_call; the original alone when off).
pub fn present_render_call(original: Option<MoveFn>, object: Opaque) {
    ui_thread::present(object.value(), || present_render_call_c(original, object));
}

/// The map and the fullscreen menus in an extra frame, and the measurement of every call (ui_frames' uif_frame).
pub fn ui_frame(word: Word<u64>) {
    ui_frame_c(word.as_ptr().cast::<Volatile<u64>>());
}

/// render_rng_execute's C arguments: the caller's word (C dereferences it), the insert count (NULL none).
fn execute_c(
    original: Option<MoveFn>,
    object: Opaque,
    word: *mut Volatile<u64>,
    inserts: *const Volatile<u64>,
) {
    let word = Word::from_c(word.cast::<u64>()).expect("render_rng_execute word");
    let inserts = Word::from_c(inserts.cast_mut().cast::<u64>());
    renders_set::execute(original, object, word, inserts);
}

x4::c_api! {
    module "presentation/render/render_rng" prefix x4rrng;
    state {
        render_rng_active: Volatile<c_long> = STATE.active;
        render_rng_mode: c_int = STATE.mode;
        render_rng_installed: c_int = STATE.installed;
        render_rng_restored: c_int = STATE.restored;
        render_rng_state: u64 = STATE.word;
        render_rng_calls: u64 = STATE.calls;
        render_rng_steps: u64 = STATE.steps;
        render_rng_unknown: u64 = STATE.unknown;
        render_rng_ids: u64 = STATE.ids;
        render_rng_foreign: u64 = STATE.foreign;
        render_rng_frame: u64 = STATE.frame;
        render_rng_frame_calls: u64 = STATE.frame_calls;
        render_rng_frame_steps: u64 = STATE.frame_steps;
        render_rng_frame_ids: u64 = STATE.frame_ids;
        render_rng_entry: u64 = STATE.entry;
        render_rng_exit: u64 = STATE.exit;
        render_rng_failures: Volatile<i64> = STATE.failures;
        render_rng_stage: CText = STATE.stage;
    }
    hubs {
        render_rng_in_slot: Volatile<c_long> = IN_SLOT;
    }
    functions {
        fn render_rng_step(v: u64) -> u64 = steps_count::step(v);
        fn render_rng_distance(from: u64, to: u64) -> u64 = steps_count::distance(from, to);
        fn render_rng_execute(original: Option<extern "C" fn(Opaque)>, object: Opaque, word: *mut Volatile<u64>,
                              inserts: *const Volatile<u64>) = execute_c(original, object, word, inserts);
        fn render_rng_swap(expected: *mut c_void, value: *mut c_void) -> c_int =
            flag(entry_install::swap(Address::new(expected as usize), Address::new(value as usize)));
        fn render_rng_pins() -> c_int = flag(pins_verify::pins());
        fn render_rng_foreign_patch() -> c_int = flag(pins_verify::foreign_patch());
        fn render_rng_arm(mode: c_int) -> c_int = flag(session_arm::arm(mode));
        fn render_rng_check() -> c_int = flag(entry_verify::check());
        fn render_rng_restore() = entry_install::restore();
        fn render_rng_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        #[hook] fn render_rng_move(object: Opaque) = picture(object);
    }
    lua {
        lua_render_rng_split = lua_export::render_rng_split;
        lua_render_rng_split_status = lua_export::render_rng_split_status;
    }
    imports {
        fn display_sample() = "rdisp_sample()";
        fn smooth_sample() = "rsm_sample()";
        fn shots_sample() = "rshot_sample()";
        fn foot_sample() = "rfoot_sample()";
        fn presenting_other() -> c_int = "(int)(pres_active && pres_slot >= 2)";
        fn presented_slot() -> c_int = "(int)(pres_active ? pres_slot : 0)";
        fn present_enter() -> c_int = "predict_present_enter()";
        fn present_leave(entered: c_int) = "predict_present_leave(entered)";
        fn display_enter() -> c_int = "rdisp_enter()";
        fn display_leave(entered: c_int) = "rdisp_leave(entered)";
        fn follow_enter(displayed: c_int) -> c_int = "rdisp_follow_enter(displayed)";
        fn follow_leave(entered: c_int) = "rdisp_follow_leave(entered)";
        fn others_enter() -> c_int = "rdisp_others_enter()";
        fn others_leave(entered: c_int) = "rdisp_others_leave(entered)";
        fn shots_enter() -> c_int = "rshot_enter()";
        fn shots_leave(entered: c_int) = "rshot_leave(entered)";
        fn foot_enter() -> c_int = "rfoot_enter()";
        fn foot_leave(entered: c_int) = "rfoot_leave(entered)";
        fn radar_enter() -> c_int = "rradar_enter()";
        fn radar_leave(entered: c_int) = "rradar_leave(entered)";
        fn aim_enter() -> c_int = "paimp_enter()";
        fn aim_leave(entered: c_int) = "paimp_leave(entered)";
        fn display_clock_enter() = "dclk_frame_enter()";
        fn display_clock_leave() = "dclk_frame_leave()";
        fn ring_enter() -> c_int = "scl_ring_enter()";
        fn ring_leave(entered: c_int) = "scl_ring_leave(entered)";
        fn foot_frame() = "rfoot_frame()";
        fn present_render_call_c(original: Option<extern "C" fn(Opaque)>, object: Opaque) = "pres_render_call(original, object)";
        fn ui_frame_c(word: *mut Volatile<u64>) = "uif_frame(word)";
        fn slot10_done(ticks: i64) = "rf_slot10_done(ticks)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn watched() -> c_int = "pcen_watching()";
        fn watch(on: c_int) = "pcen_watch(on)";
    }
    constants {
        RENDER_RNG_ENTRY = game_render::proposed::site::VTABLE_MOVE_SITE.rva;
        RENDER_RNG_MOVE = game_render::function::MOVE.rva;
        RENDER_RNG_CLIENT_ENTRY = game_client::proposed::global::RENDER_BANK_ENTRY.rva;
        RENDER_RNG_CLIENT = game_client::proposed::function::RENDER.rva;
        RENDER_RNG_CAMERA_ENTRY = camera::proposed::global::VTABLE_RENDER_ENTRY.rva;
        RENDER_RNG_CAMERA = camera::proposed::function::RENDER.rva;
        RENDER_RNG_ID_MAP = universe_id::global::MAP.rva;
        RENDER_RNG_DOMAIN = DOMAIN;
        RENDER_RNG_STEP_BOUND = STEP_BOUND;
        RENDER_RNG_OFF = Mode::OFF.value();
        RENDER_RNG_SPLIT = Mode::SPLIT.value();
        RENDER_RNG_OBSERVE = Mode::OBSERVE.value();
    }
}
