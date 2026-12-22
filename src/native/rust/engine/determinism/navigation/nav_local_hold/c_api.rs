//! The refresh entry, local hold and status exposed to the gate and its native tests.
use core::ffi::c_void;

use x4::c::{Volatile, c_char, c_int, c_uint, flag};
use crate::win_ffi::{c_long, c_ulong};
use x4::data::{linear_flight_control_model, navigation_controller};
use x4::ffi::slice_mut;
use x4::thread::Handle;
use x4::{Address, CText, Row};

use super::before_read::read_before;
use super::calls_hold::hold;
use super::entry_switch::install;
use super::hold_arm::{arm, take_rows, walk_refresh};
use super::hook_restore::{check, overlaps, owned, restore, unpatch_copy};
use super::hook_route::route;
use super::page_write::{WHOLE, entry_state, pins};
use super::phases_find::phase;
use super::rows_write::{frames_write, row_kind};
use super::state::STATE;
use super::status_write::status_write;
use super::step_hold;
use super::types::{Before, CODE, FRAMES, HEAD, ROWS, STUB, Scope, TEXT_BYTES, TRAMPOLINE};

/// A UI move runs (C's uirep_ui_depth > 0 reads the depth).
pub fn ui_move_depth() -> i32 {
    ui_move_depth_c()
}

/// A presentation's scope is open (C's pres_open).
pub fn presentation_open() -> bool {
    presentation_open_c() != 0
}

/// The render pass runs in its slot (C's render_rng_in_slot).
#[allow(dead_code)]
pub fn render_in_slot() -> bool {
    render_in_slot_c() != 0
}

/// The UI replay's dispatch depth (C's uirep_dispatch_depth).
pub fn dispatch_depth() -> i32 {
    dispatch_depth_c()
}

/// The thread in a client-only view call (C's rid_scope_thread; 0: none).
pub fn view_scope_thread() -> u32 {
    view_scope_thread_c()
}

/// The claims' damage is being applied (C's hitn_apply_depth): the simulation's, never a local phase.
pub fn claims_damage_applying() -> bool {
    claims_damage_c() != 0
}

/// The hook's entry (C's `(void *)nrw_hook`: the shell's name of the Rust export).
pub fn hook_entry() -> Address {
    hook_entry_c()
}

/// The preview hold's step (C's `(void *)nlh_step`: the shell's name of the Rust export).
pub fn step_entry() -> Address {
    step_entry_c()
}

/// A render-only frame is open (C's rf_frame_open).
pub fn render_frame_open() -> bool {
    render_frame_open_c() != 0
}

/// X4's entry bytes (C's nrw_original): its first instruction.
pub fn original() -> [u8; HEAD] {
    core::array::from_fn(|i| original_byte_c(i as c_uint))
}

/// `dest.len()` bytes at `source` through the gate's view (C's read_local); false when any was unreadable.
pub fn read_local(source: Address, dest: &mut [u8]) -> bool {
    read_local_c(source, dest.as_mut_ptr().cast(), dest.len()) != 0
}

/// X4's entry from `expected` to `value` by the gate's view swap (C's view_cas_bytes); false when it held
/// other bytes.
pub fn swap_entry(expected: &[u8; HEAD], value: &[u8; HEAD]) -> bool {
    let rva = WHOLE.rva;
    view_cas_bytes_c(rva, expected.as_ptr(), value.as_ptr(), HEAD as c_uint) != 0
}

/// The thread freezer (portable math's): every other thread suspended and the page-protection lock held.
pub fn freeze() -> bool {
    freeze_c() != 0
}

/// The frozen threads resumed and the lock left.
pub fn thaw() {
    thaw_c();
}

/// The number of threads the freezer holds.
pub fn frozen_count() -> usize {
    frozen_count_c() as usize
}

/// Frozen thread `i`'s handle.
pub fn frozen_thread(i: usize) -> Option<Handle> {
    Handle::from_raw(frozen_thread_c(i as c_uint))
}

/// The gate's view over a C copy: nothing touched unless our jump lies in it.
fn unpatch_copy_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(source as usize, bytes, || slice_mut(copy.cast::<u8>(), bytes));
}

/// C's nrw_row_kind over the Rust row.
#[allow(clippy::too_many_arguments)]
fn row_kind_c(
    out: *mut c_char,
    capacity: usize,
    kind: *const c_char,
    tick: u64,
    ui: c_int,
    caller: usize,
    before: *const Before,
    won: c_int,
    held: c_int,
    scope: *const c_char,
    frames: *const c_char,
) -> c_int {
    let before = x4::ffi::get(before);
    let frames = x4::ffi::cstr(frames).unwrap_or(&[]);
    x4::c::row(out, capacity, |text: &mut Row<'_>| {
        let (kind, scope) = (CText::from_c(kind), CText::from_c(scope));
        row_kind(text, kind, tick, ui, caller, &before, won, held != 0, scope, frames);
    })
}

/// C's nlh_hold: `before` written when `scope` is a phase.
#[allow(clippy::too_many_arguments)]
fn hold_c(
    nav: *const u8,
    scope: c_uint,
    sel: u32,
    have_now: c_int,
    now: f64,
    tick: u64,
    caller: usize,
    before: *mut Before,
) -> c_int {
    match hold(Address::new(nav as usize), Scope::from(scope), sel, have_now != 0, now, tick, caller) {
        Some(answer) => {
            x4::ffi::put(before, answer.before);
            flag(answer.held)
        }
        None => 0,
    }
}

x4::c_api! {
    module "determinism/navigation/nav_local_hold" prefix x4nlh;
    state {
        nrw_installed: c_int = STATE.hook.installed;
        nrw_restored: c_int = STATE.hook.restored;
        nrw_page: Address = STATE.hook.page;
        nrw_any: Volatile<c_long> = STATE.hook.any;
        nrw_selector: *mut Volatile<u32> = STATE.hook.selector;
        nrw_stage: CText = STATE.hook.stage;
        nlh_on: Volatile<c_long> = STATE.hold.on;
        nlh_held: u64 = STATE.hold.held;
        nlh_ticks: u64 = STATE.hold.ticks;
        nlh_tick_last: u64 = STATE.hold.tick_last;
        nlh_first_tick: u64 = STATE.hold.first_tick;
        nlh_first_owner: u64 = STATE.hold.first_owner;
        nlh_last_owner: u64 = STATE.hold.last_owner;
        nlh_scopes: [u64; 5] = STATE.hold.scopes;
        nlh_pair_owner: [u64; 32] = STATE.hold.pair_owner;
        nlh_pair_caller: [usize; 32] = STATE.hold.pair_caller;
        nlh_pairs: c_uint = STATE.hold.pairs;
        nlh_text: [c_char; 20480] = STATE.hold.text;
        nlh_text_used: usize = STATE.hold.text_used;
        nlh_stage: CText = STATE.hold.stage;
        nrw_failures: Volatile<i64> = STATE.hook.failures;
        nlh_step_native: Option<extern "C" fn(*mut c_void, *const c_void, f32, f64)> = STATE.step.native;
        nlh_step_installed: c_int = STATE.step.installed;
        nlh_steps_held: u64 = STATE.step.held;
        nlh_step_tick: u64 = STATE.step.tick;
    }
    functions {
        fn nrw_read_before(nav: *const u8, sel: u32, have_now: c_int, now: f64, b: *mut Before) =
            x4::ffi::put(b, read_before(Address::new(nav as usize), sel, have_now != 0, now));
        fn nrw_row_kind(
            out: *mut c_char,
            capacity: usize,
            kind: *const c_char,
            tick: u64,
            ui: c_int,
            caller: usize,
            b: *const Before,
            won: c_int,
            held: c_int,
            scope: *const c_char,
            frames: *const c_char
        ) -> c_int = row_kind_c(out, capacity, kind, tick, ui, caller, b, won, held, scope, frames);
        fn nrw_frames(out: *mut c_char, capacity: usize) =
            frames_write(x4::ffi::slice_mut(out.cast::<u8>(), capacity));
        fn nlh_scope() -> c_uint = phase().value();
        fn nlh_hold(
            nav: *const u8,
            scope: c_uint,
            sel: u32,
            have_now: c_int,
            now: f64,
            tick: u64,
            caller: usize,
            b: *mut Before
        ) -> c_int = hold_c(nav, scope, sel, have_now, now, tick, caller, b);
        fn nrw_walk_refresh() -> *mut c_void = walk_refresh().as_c().cast();
        fn nlh_arm() -> c_int = flag(arm());
        fn nlh_take_rows(out: *mut c_char, capacity: usize) -> usize =
            take_rows(x4::ffi::slice_mut(out.cast::<u8>(), capacity));
        fn nlh_status(out: *mut c_char, capacity: usize) -> c_int = x4::c::row(out, capacity, status_write);
        #[return_address] fn nrw_hook(
            nav: *mut c_void,
            a2: *mut c_void,
            a3: *mut c_void,
            a4: *mut c_void,
            ret: Address
        ) -> u64 = route(nav, a2, a3, a4, ret);
        fn nrw_install() -> c_int = flag(install());
        fn nrw_pins() -> c_int = flag(pins());
        fn nrw_state() -> c_int = entry_state().value();
        fn nrw_owned() -> c_int = flag(owned());
        fn nrw_check() -> c_int = flag(check());
        fn nrw_restore() = restore();
        fn nrw_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(source as usize, bytes));
        fn nrw_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        #[hook] fn nlh_step(model: *mut c_void, pose: *const c_void, dt: f32, time: f64) =
            step_hold::step(model, pose, dt, time);
        fn nlh_step_owned() -> c_int = flag(step_hold::owned());
        fn nlh_step_arm(enabled: c_int) -> c_int = flag(step_hold::arm(enabled != 0));
        fn nlh_step_restore() = step_hold::restore();
    }
    imports {
        fn ui_move_depth_c() -> c_long = "uirep_ui_depth";
        fn presentation_open_c() -> c_long = "pres_open";
        fn render_in_slot_c() -> c_long = "render_rng_in_slot";
        fn dispatch_depth_c() -> c_long = "uirep_dispatch_depth";
        fn view_scope_thread_c() -> c_ulong = "(unsigned long)rid_scope_thread";
        fn claims_damage_c() -> c_long = "hitn_apply_depth";
        fn hook_entry_c() -> Address = "(unsigned char *)(void *)nrw_hook";
        fn step_entry_c() -> Address = "(unsigned char *)(void *)nlh_step";
        fn render_frame_open_c() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn original_byte_c(i: c_uint) -> u8 = "nrw_original[i]";
        fn read_local_c(from: Address, to: *mut c_void, bytes: usize) -> c_int =
            "read_local(from, to, bytes)";
        fn view_cas_bytes_c(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(rva, expected, value, n)";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
    }
    constants {
        NRW_ENTRY = WHOLE.rva;
        NRW_RESUME = WHOLE.rva + HEAD as u32;
        NRW_SIZE = WHOLE.size;
        NRW_SELECTOR = navigation_controller::proposed::global::BANK_READ.rva;
        NRW_STAMP = navigation_controller::proposed::REFRESHED_TIME;
        NRW_CURSOR = navigation_controller::REFRESHED_BANK;
        NRW_OWNER = navigation_controller::OWNER;
        NRW_STUB = STUB;
        NRW_TRAMP = TRAMPOLINE;
        NRW_CODE = CODE;
        NRW_FRAMES = FRAMES;
        NLH_ROWS = ROWS;
        NLH_NONE = Scope::NONE.0;
        NLH_UI = Scope::UI.0;
        NLH_DISPATCH = Scope::DISPATCH.0;
        NLH_PRESENT = Scope::PRESENT.0;
        NLH_RENDER = Scope::RENDER.0;
        NLH_VIEW = Scope::VIEW.0;
        NLH_STEP_SLOT = linear_flight_control_model::proposed::site::VTABLE_STEP_ENTRY.rva;
        NLH_STEP = step_hold::STEP.rva;
        NLH_STEP_SIZE = step_hold::STEP.size;
    }
    layouts {
        type nrw_before = Before {
            ok: ok, refresh: refresh, have_now: have_now, now: now, stamp: stamp, sel: sel, cursor: cursor,
            owner: owner,
        };
    }
}

/// The text array's size is C's (`char nlh_text[NLH_ROWS * 640u]`).
const _: () = assert!(TEXT_BYTES == 20480);
