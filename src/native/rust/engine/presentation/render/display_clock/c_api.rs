//! What the C unit sees of the display clock while C code still reads it (tools/dev/rust_shell.py): the state the
//! tests and fx_clock read and write, the entry points, the three hooks; and the module's C neighbours: the
//! animation clock's thread time, render_rng's slot, render_display's offset, fx_clock's draw count and the effect
//! draw slot word (C-owned in c_shared.h).
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{effect_object, frame, glow_render_param, render, timer};
use x4::hook::Code;
use x4::{Address, CText};

use super::state::STATE;
use super::types::SITES as DCLK_SITES;
use super::types::{CALL_BYTES, SITE_EFFECT, SITE_GLOW, SITES, USER_CLOCK, USER_FX};
use super::{calls_set, draws_filter, hooks_install, lua_export, mains_set, status_write, times_compute};

/// The Lua status method's buffer (`char out[512]`).
pub const STATUS_BYTES: usize = 512;

/// X4's glow flicker draw (dclk_glow_fn): (self, out, t) -> out.
pub type GlowFn = extern "C" fn(*mut c_void, *mut c_void, f64) -> *mut c_void;
/// X4's effect draw (fxc_draw_fn).
pub type DrawFn = extern "C" fn(*mut c_void, u64, u64, f32, f32, u64);

/// The animation clock's thread game time word (animc_now(); NULL none).
pub fn thread_time_at() -> Address {
    thread_time()
}

/// C's sample_read of an int.
pub fn sample_read_i32(at: Address, value: &mut i32) -> bool {
    is(sample_read_int(at, value))
}

/// C's sample_read of a float.
pub fn sample_read_f32(at: Address, value: &mut f32) -> bool {
    is(sample_read_float(at, value))
}

/// C's sample_read of a pointer: None when unreadable.
pub fn sample_read_address(at: Address) -> Option<Address> {
    let mut value = Address::NULL;
    is(sample_read_pointer(at, &mut value)).then_some(value)
}

/// X4's SyncThreadGameTime at `entry`, called without arguments as C calls it.
pub fn sync_thread_game_time(entry: Address) {
    entry.as_c_fn::<extern "C" fn()>().expect("SyncThreadGameTime")();
}

/// X4's effect draw through the state's function (set when the slot was taken), called unchecked as C does.
pub fn draw_original(object: Address, a2: u64, a3: u64, a4: f32, a5: f32, a6: u64) {
    let draw = STATE.patches.draw_original.get().expect("fxc_draw_original");
    draw(object.as_c().cast::<c_void>(), a2, a3, a4, a5, a6);
}

/// X4's glow flicker draw through the state's function, called unchecked as C does.
pub fn glow_original(object: Address, out: Address, t: f64) -> Address {
    let glow = STATE.patches.glow_original.get().expect("dclk_glow_original");
    Address::new(glow(object.as_c().cast::<c_void>(), out.as_c().cast::<c_void>(), t) as usize)
}

/// X4's effect draw at `entry` as a function.
pub fn draw_at(entry: Address) -> Option<DrawFn> {
    entry.as_c_fn::<DrawFn>()
}

/// X4's glow flicker draw at `entry` as a function.
pub fn glow_at(entry: Address) -> Option<GlowFn> {
    entry.as_c_fn::<GlowFn>()
}

/// The effect draw hook's code (what X4's vtable entry holds while the slot is ours).
pub fn draw_counter_code() -> Address {
    Code::of::<DrawFn>(c_functions::fxc_draw_counter).address()
}

/// The glow hook's code.
pub fn glow_wrapper_code() -> Address {
    Code::of::<GlowFn>(c_functions::dclk_glow_wrapper).address()
}

/// The main thread's draw hook's code (our stub jumps there).
pub fn begin_sync_code() -> Address {
    Code::of::<extern "C" fn()>(c_functions::dclk_begin_sync).address()
}

/// view_points' code compare-and-swap of the call site's five bytes (view_cas_bytes): whether written.
pub fn view_cas_bytes(rva: u32, expected: &[u8; CALL_BYTES], value: &[u8; CALL_BYTES]) -> bool {
    is(view_cas_bytes_c(rva, expected, value))
}

/// The effect draw slot word while swapped (fxc_draw_slot; NULL not).
pub fn draw_slot() -> Address {
    Address::new(draw_slot_c() as usize)
}

/// Sets fxc_draw_slot.
pub fn draw_slot_set(entry: Address) {
    draw_slot_set_c(entry.as_c().cast::<c_void>());
}

/// The Lua status method's text: `out[0] = 0`, the row when the UI is accepted, srow_done; the length kept.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = if accept_ui() != 0 { row(pointer, STATUS_BYTES, status_write::status) } else { 0 };
    let n = srow_done(CText::of(c"display_clock_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// dclk_enter_call's C arguments: the slot and saved value written only when given.
fn enter_call_c(site: c_uint, slot: *mut *mut f64, saved: *mut f64) -> c_int {
    match calls_set::enter(site) {
        Some((at, value)) => {
            assert!(!slot.is_null() && !saved.is_null(), "dclk_enter_call");
            put(saved, value);
            put(slot, at.as_c().cast::<f64>());
            1
        }
        None => 0,
    }
}

x4::c_api! {
    module "presentation/render/display_clock" prefix x4dclk;
    state {
        dclk_half_d: [f64; 2] = STATE.half_d;
        dclk_half_frame: [u64; 2] = STATE.half_frame;
        dclk_main_last: f64 = STATE.main.last;
        dclk_main_set: c_int = STATE.main.set;
        dclk_main_draws: u64 = STATE.main.draws;
        dclk_main_given: u64 = STATE.main.given;
        dclk_main_x4_zero: u64 = STATE.main.x4_zero;
        dclk_main_our_zero: u64 = STATE.main.our_zero;
        dclk_main_restored: u64 = STATE.main.restored;
        dclk_main_test: Option<extern "C" fn() -> c_int> = STATE.main_test;
        dclk_sync_test: Option<extern "C" fn()> = STATE.sync_test;
        dclk_mode: c_int = STATE.mode;
        dclk_step_t: f64 = STATE.frame.step_t;
        dclk_dt: f64 = STATE.frame.dt;
        dclk_last: f64 = STATE.frame.last;
        dclk_frame_d: f64 = STATE.frame.d;
        dclk_frames: u64 = STATE.frame.frames;
        dclk_moved: u64 = STATE.frame.moved;
        dclk_still: u64 = STATE.frame.still;
        dclk_back: u64 = STATE.frame.back;
        dclk_clamped: u64 = STATE.frame.clamped;
        dclk_calls: [u64; DCLK_SITES] = STATE.calls;
        dclk_given: [u64; DCLK_SITES] = STATE.given;
        dclk_offset_test: Option<extern "C" fn() -> f64> = STATE.offset_test;
    }
    functions {
        fn dclk_frame_enter() = times_compute::enter();
        fn dclk_frame_leave() = times_compute::leave();
        fn dclk_enter_call(site: c_uint, slot: *mut *mut f64, saved: *mut f64) -> c_int =
            enter_call_c(site, slot, saved);
        fn dclk_leave_call(slot: *mut f64, saved: f64) = calls_set::leave(Address::new(slot as usize), saved);
        fn dclk_main_restore() = mains_set::restore();
        fn dclk_arm(on: c_int) -> c_int = flag(hooks_install::arm(on != 0));
        fn fxc_draw_use(who: c_uint, on: c_int) -> c_int = flag(hooks_install::draw_use(who, on != 0));
        fn dclk_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        #[hook] fn dclk_begin_sync() = mains_set::begin_sync();
        #[hook] fn fxc_draw_counter(object: *mut c_void, a2: u64, a3: u64, a4: f32, a5: f32, a6: u64) =
            draws_filter::effect(Address::new(object as usize), a2, a3, a4, a5, a6);
        #[hook] fn dclk_glow_wrapper(object: *mut c_void, out: *mut c_void, t: f64) -> *mut c_void =
            draws_filter::glow(Address::new(object as usize), Address::new(out as usize), t).as_c().cast::<c_void>();
    }
    lua {
        lua_display_clock = lua_export::display_clock;
        lua_display_clock_status = lua_export::display_clock_status;
    }
    imports {
        fn thread_time() -> Address = "(unsigned char *)animc_now()";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn main_thread() -> u32 = "main_thread";
        fn render_in_slot() -> c_long = "InterlockedCompareExchange(&render_rng_in_slot, 0, 0)";
        fn display_offset() -> f64 = "rdisp_display_offset()";
        fn sample_read_int(at: Address, value: &mut i32) -> c_int = "sample_read(at, value, 4)";
        fn sample_read_float(at: Address, value: &mut f32) -> c_int = "sample_read(at, value, 4)";
        fn sample_read_pointer(at: Address, value: &mut Address) -> c_int = "sample_read(at, value, 8)";
        fn draw_slot_c() -> *mut c_void = "(void *)fxc_draw_slot";
        fn draw_slot_set_c(entry: *mut c_void) = "(void)(fxc_draw_slot = entry)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn view_cas_bytes_c(rva: c_uint, expected: &[u8; 5], value: &[u8; 5]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 5)";
    }
    constants {
        DCLK_GLOW_VT = glow_render_param::global::VTABLE.rva;
        DCLK_GLOW_SLOT = glow_render_param::slot::FLICKER.0;
        DCLK_GLOW_FN = glow_render_param::proposed::function::FLICKER.rva;
        DCLK_EFFECT = SITE_EFFECT;
        DCLK_GLOW = SITE_GLOW;
        DCLK_SITES = SITES;
        DCLK_LIST_INDEX = render::global::READ_INDEX.rva;
        DCLK_RENDER_DELTA = render::global::REAL_DELTA.rva;
        DCLK_SYNC_SITE = frame::site::BEGIN_THREADED_RENDER_SYNC_CALL_SITE.rva;
        DCLK_SYNC_FN = timer::function::SYNC_THREAD_GAME_TIME.rva;
        FXC_EFFECT_VT = effect_object::global::VTABLE.rva;
        FXC_DRAW_SLOT = effect_object::proposed::slot::DRAW.0;
        FXC_DRAW_FN = effect_object::proposed::function::DRAW.rva;
        FXC_DRAW_USER_FX = USER_FX;
        FXC_DRAW_USER_CLOCK = USER_CLOCK;
    }
}
