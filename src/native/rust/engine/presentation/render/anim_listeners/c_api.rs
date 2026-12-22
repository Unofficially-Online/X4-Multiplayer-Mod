//! What the C unit sees of anim listeners while C code still reads it (tools/dev/rust_shell.py): the state under its
//! C names (kept C's arm writes the jump and the rule; tests set the seams and read the counters), the serve hook X4
//! calls through the slots' page, the local context anim_clock and timed_sweep ask, the cache test nav_mesh's watch
//! asks, the rows, and the neighbours: pilot_native (pnat_base), pilot_slots (the page), view_points (the scope,
//! the CAS), scope_flags (the quick answer), x4/unwind.h (the stack, its compare), join_world, world_identity.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, refer_slice, row_length};
use crate::win_ffi::c_long;
use x4::data::{animation_controller, component};
use x4::{Address, CText, Row};

use super::state::{SCOPES, STATE};
use super::types::{FRAMES, RING, ROW_FRAMES, ServedRow, WATCH_MAX, WATCH_RING, WatchRow};
use super::{
    cache_find, context_find, hook_restore, lua_export, serve_resolve, served_write, status_write,
    watch_write,
};

/// X4's serve function (controller, state) (C: animl_fn).
pub type ServeFn = extern "C" fn(*mut c_void, *mut c_void);
/// A test's scope (C: animl_scope_test).
pub type ScopeTest = extern "C" fn() -> c_uint;
/// A test's stack (C: animl_capture_test).
pub type CaptureTest = extern "C" fn(*mut *mut c_void, c_uint) -> u16;

/// No client-local scope (view_points' VIEW_UI_NONE).
pub const SCOPE_NONE: u32 = 0;
/// The render pass (VIEW_UI_RENDER).
pub const SCOPE_RENDER: u32 = 4;
/// A camera event (VIEW_UI_CAMERA).
pub const SCOPE_CAMERA: u32 = 6;
/// The scopes the row shows, in its order: present, view, dispatch, render, slot 6, camera (VIEW_UI_*).
pub const SCOPES_SHOWN: [u32; 6] = [1, 2, 3, SCOPE_RENDER, 5, SCOPE_CAMERA];
/// The slots' near page: the stub to the serve hook (C: ANIML_STUB).
pub const STUB: usize = 0x520;
/// The slots' near page: X4's first instruction, then on (C: ANIML_TRAMPOLINE).
pub const TRAMPOLINE: usize = 0x540;

/// A captured stack: our own buffer, or frames a C caller hands over.
pub enum Frames<'a> {
    /// Return addresses we captured.
    Ours(&'a [usize]),
    /// Return addresses a C caller passed (a test, nav_mesh's watch).
    Theirs(&'a [*mut c_void]),
}

impl Frames<'_> {
    /// The return addresses in order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        let (ours, theirs): (&[usize], &[*mut c_void]) = match self {
            Frames::Ours(ours) => (ours, &[]),
            Frames::Theirs(theirs) => (&[], theirs),
        };
        ours.iter().copied().chain(theirs.iter().map(|frame| *frame as usize))
    }
}

/// The image the pilot modules know (pilot_native's pnat_base; a C test's stand-in).
pub fn native_base() -> Address {
    Address::new(native_base_c())
}

/// The view scope of the call: the test's seam, else view_ui_scope() (a stack walk).
pub fn view_scope() -> u32 {
    match STATE.scope_test.get() {
        Some(test) => test(),
        None => view_scope_c(),
    }
}

/// unwind_capture(0, FRAMES): the gate's walk through its stub pages; the count.
#[inline(always)]
pub fn capture_unwind(frames: &mut [usize; FRAMES]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); FRAMES];
    let got = x4::stack::capture(0, &mut raw);
    copy_frames(&raw, got, frames)
}

/// RtlCaptureStackBackTrace(0, FRAMES): it stops at the gate's stub pages; the count.
#[inline(always)]
pub fn capture_rtl(frames: &mut [usize; FRAMES]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); FRAMES];
    let got = x4::os::capture_rtl(0, &mut raw);
    copy_frames(&raw, got, frames)
}

/// A test's stack.
pub fn capture_of_test(test: CaptureTest, frames: &mut [usize; FRAMES]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); FRAMES];
    let got = usize::from(test(raw.as_mut_ptr(), FRAMES as c_uint));
    copy_frames(&raw, got, frames)
}

/// The first `got` frames as addresses (at most FRAMES).
fn copy_frames(raw: &[*mut c_void; FRAMES], got: usize, frames: &mut [usize; FRAMES]) -> usize {
    let got = got.min(FRAMES);
    for (out, frame) in frames.iter_mut().zip(raw.iter()).take(got) {
        *out = *frame as usize;
    }
    got
}

/// The scope flags' quick answer for the cache query (core/scope_flags.h scf_quick(SCF_Q_CACHE)).
pub fn scope_flags_quick() -> u32 {
    scope_flags_quick_c()
}

/// The scope flags' compare of the cache query with the walk's answer.
pub fn scope_flags_compare(walk: u32, flags: u32) {
    scope_flags_compare_c(walk, flags);
}

/// The unwind compare is on (native_gate_unwind_compare; an interlocked read).
pub fn unwind_compare_on() -> bool {
    unwind_compare_on_c() != 0
}

/// One compare of the two walks' cache answers.
pub fn unwind_compare_note(longer: bool, old_answer: u32, new_answer: u32) {
    unwind_compare_note_c(c_int::from(longer), old_answer, new_answer);
}

/// The object of a runtime ID (session/join/join_world.h join_object); NULL none.
pub fn join_object(runtime: u64) -> Address {
    Address::new(join_object_c(runtime))
}

/// The portable key of a runtime ID and its class (world_identity_key).
pub fn world_identity_key(runtime: u64, key_class: &mut u32) -> u64 {
    world_identity_key_c(runtime, key_class)
}

/// The class of no key (WORLD_KEY_NONE).
pub fn world_key_none() -> u32 {
    world_key_none_c()
}

/// The trampoline on the slots' page as X4's function (C calls `pslot_page + ANIML_TRAMPOLINE` unchecked).
pub fn trampoline() -> ServeFn {
    Address::new(slot_page_c()).offset(TRAMPOLINE).as_c_fn::<ServeFn>().expect("pslot_page trampoline")
}

/// X4's serve function (or the test's).
pub fn call_serve(serve: ServeFn, controller: Address, state: Address) {
    serve(controller.as_c().cast(), state.as_c().cast());
}

/// X4's entry bytes back by the CAS.
pub fn entry_restore() -> bool {
    entry_restore_c() != 0
}

/// The kept C arm (animl_arm: pins, the slots' page, stub, trampoline, the entry's jump).
pub fn arm(cache_rule: c_int) -> bool {
    arm_c(cache_rule) != 0
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// srow_done of the ANIM_LISTENERS row in `out` with the status answer: the length to push.
pub fn status_done(out: &mut [u8], answer: c_int) -> c_int {
    srow_done_c(c"anim_listeners_status".as_ptr(), out.as_mut_ptr().cast(), out.len(), answer)
}

/// C's served-post note with C's arguments.
#[allow(clippy::too_many_arguments)]
fn note_served_c(
    controller: *mut u8,
    begin: *mut *mut c_void,
    end: *mut *mut c_void,
    state: *mut c_void,
    scope: c_uint,
    frames: *mut *mut c_void,
    got: u16,
) {
    served_write::note_served(&served_write::Served {
        controller: Address::new(controller as usize),
        begin: begin as usize,
        end: end as usize,
        state: Address::new(state as usize),
        scope,
        frames: Frames::Theirs(refer_slice(frames.cast_const(), usize::from(got))),
    });
}

/// A row text into C's buffer.
fn row_text_c(out: *mut c_char, capacity: usize, text: impl FnOnce(&mut Row) -> c_int) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    text(&mut row)
}

x4::c_api! {
    module "presentation/render/anim_listeners" prefix x4animl;
    state {
        animl_patched: [u8; 5] = STATE.patched;
        animl_installed: c_int = STATE.installed;
        animl_why: CText = STATE.why;
        animl_calls: Volatile<i64> = STATE.calls;
        animl_waiting: Volatile<i64> = STATE.waiting;
        animl_held: [Volatile<i64>; 7] = STATE.held;
        animl_held_cache: Volatile<i64> = STATE.held_cache;
        animl_cache_rule: c_int = STATE.cache_rule;
        animl_last_tick: u64 = STATE.last_tick;
        animl_last_state: u64 = STATE.last_state;
        animl_last_scope: c_uint = STATE.last_scope;
        animl_served: Volatile<i64> = STATE.served;
        animl_served_digest: u64 = STATE.served_digest;
        animl_ring: [ServedRow; 4096] = STATE.ring;
        animl_original_test: Option<extern "C" fn(*mut c_void, *mut c_void)> = STATE.original_test;
        animl_scope_test: Option<extern "C" fn() -> c_uint> = STATE.scope_test;
        animl_capture_test: Option<extern "C" fn(*mut *mut c_void, c_uint) -> u16> = STATE.capture_test;
        animw_watch: [u64; 8] = STATE.watch;
        animw_count: c_uint = STATE.watch_count;
        animw_ring: [WatchRow; 8192] = STATE.watch_ring;
        animw_rows: Volatile<i64> = STATE.watch_rows;
    }
    functions {
        fn animl_local_context() -> c_uint = context_find::local_context();
        #[hook] fn animl_serve(controller: *mut c_void, state: *mut c_void) =
            serve_resolve::serve_entry(Address::new(controller as usize), Address::new(state as usize));
        fn animl_serve_impl(original: Option<extern "C" fn(*mut c_void, *mut c_void)>, controller: *mut u8, state: *mut c_void) -> c_int =
            flag(serve_resolve::serve(original.expect("animl_serve_impl original"), Address::new(controller as usize), Address::new(state as usize)));
        fn animl_note_served(controller: *mut u8, begin: *mut *mut c_void, end: *mut *mut c_void, state: *mut c_void, scope: c_uint, frames: *mut *mut c_void, got: u16) =
            note_served_c(controller, begin, end, state, scope, frames, got);
        fn animl_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            row_text_c(out, cap, |row| served_write::row_text(index, row));
        fn animw_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            row_text_c(out, cap, |row| watch_write::row_text(index, row));
        fn animl_under_cache(frames: *mut *mut c_void, got: u16) -> c_int =
            flag(cache_find::under_cache(&Frames::Theirs(refer_slice(frames.cast_const(), usize::from(got)))));
        fn animl_restore() = hook_restore::restore();
        fn animl_status(out: *mut c_char, capacity: usize) -> c_int = row_length(out, capacity, status_write::status);
    }
    lua {
        lua_anim_listeners = lua_export::anim_listeners;
        lua_anim_listeners_status = lua_export::anim_listeners_status;
        lua_anim_watch = lua_export::anim_watch;
        lua_anim_watch_row = lua_export::anim_watch_row;
        lua_anim_listeners_row = lua_export::anim_listeners_row;
    }
    imports {
        fn native_base_c() -> usize = "(uintptr_t)pnat_base";
        fn slot_page_c() -> usize = "(uintptr_t)pslot_page";
        fn view_scope_c() -> c_uint = "view_ui_scope()";
        fn scope_flags_quick_c() -> c_uint = "scf_quick(1u)";
        fn scope_flags_compare_c(walk: c_uint, flags: c_uint) = "scf_compare(1u, walk, flags)";
        fn unwind_compare_on_c() -> c_long = "InterlockedCompareExchange(&unwind_compare_on, 0, 0)";
        fn unwind_compare_note_c(longer: c_int, old_answer: u32, new_answer: u32) =
            "unwind_compare_note(UNWIND_TEST_ANIML, longer, old_answer, new_answer, stats.issued)";
        fn join_object_c(runtime: u64) -> usize = "(uintptr_t)join_object(runtime)";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none_c() -> c_uint = "WORLD_KEY_NONE";
        fn entry_restore_c() -> c_int = "pview_cas(ANIML_TARGET, animl_patched, animl_head, 5)";
        fn arm_c(cache_rule: c_int) -> c_int = "animl_arm(cache_rule)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn srow_done_c(name: *const c_char, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        ANIML_TARGET = animation_controller::proposed::function::SERVE_LISTENERS.rva;
        ANIML_WAIT_BEGIN = animation_controller::WAITING_LISTENERS_BEGIN;
        ANIML_WAIT_END = animation_controller::WAITING_LISTENERS_END;
        ANIML_CACHE_LO = component::function::BUILD_CACHE.rva;
        ANIML_CACHE_HI = component::proposed::BUILD_CACHE_END;
        ANIML_STUB = STUB;
        ANIML_TRAMPOLINE = TRAMPOLINE;
        ANIML_FRAMES = FRAMES;
        ANIML_RING = RING;
        ANIML_ROW_FRAMES = ROW_FRAMES;
        ANIMW_MAX = WATCH_MAX;
        ANIMW_RING = WATCH_RING;
        VIEW_UI_SCOPES = SCOPES;
        VIEW_UI_NONE = SCOPE_NONE;
        VIEW_UI_PRESENT = SCOPES_SHOWN[0];
        VIEW_UI_VIEW = SCOPES_SHOWN[1];
        VIEW_UI_DISPATCH = SCOPES_SHOWN[2];
        VIEW_UI_RENDER = SCOPE_RENDER;
        VIEW_UI_SLOT6 = SCOPES_SHOWN[4];
        VIEW_UI_CAMERA = SCOPE_CAMERA;
    }
    layouts {
        type animl_row = ServedRow {
            tick: tick,
            state: state,
            owner: owner,
            scope: scope,
            count: count,
            classes: classes,
            frames: frames,
        };
        type animw_row = WatchRow { tick: tick, owner: owner, state: state, scope: scope, frames: frames };
    }
    c_includes {
        "presentation/render/anim_listeners/c_kept.h";
    }
}
