//! The C entry points, shared counters and typed callbacks for frame-thread scope tracking.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::void as c_void;
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::hook::Code;
use x4::patch::CodePage;
use x4::thread::Handle;
use x4::{Address, CText, mem, stack};

use super::types::*;
use super::{
    copies_restore, entries_apply, hooks_install, hooks_restore, lua_export, queries_resolve, status_write,
    thread_verify,
};

/// The camera and render entry signature, with the fourth argument in the integer register.
pub type Plain = extern "C" fn(Opaque, Opaque, Opaque, u64) -> u64;
/// BuildCache takes a double in the third position.
pub type BuildCache = extern "C" fn(Opaque, u64, f64, u64) -> u64;

/// Preserve the original pointer arguments across the depth check.
pub struct PlainArgs(Opaque, Opaque, Opaque, u64);

impl PlainArgs {
    /// Forward all four arguments unchanged.
    pub fn call(self, next: Plain) -> u64 {
        next(self.0, self.1, self.2, self.3)
    }
}

/// Preserve the original cache parameters across the depth check.
pub struct CacheArgs(Opaque, u64, f64, u64);

impl CacheArgs {
    /// Forward all four arguments unchanged.
    pub fn call(self, next: BuildCache) -> u64 {
        next(self.0, self.1, self.2, self.3)
    }

    /// The component the build is for, as a number.
    pub fn component(&self) -> usize {
        self.0.value()
    }

    /// The bank being written.
    pub fn bank(&self) -> u64 {
        self.1
    }

    /// The pass's game time.
    pub fn time(&self) -> f64 {
        self.2
    }
}

/// Use the same entry for the installed wrapper and the native test's address check.
pub fn wrapper(index: usize) -> Code {
    match index {
        CAMERA => Code::of::<Plain>(c_functions::scf_camera),
        CACHE => Code::of::<BuildCache>(c_functions::scf_cache),
        _ => Code::of::<Plain>(c_functions::scf_render),
    }
}

/// Read the raw stack, retaining the system frames and the test's unmodified count.
pub fn capture() -> ([usize; TOP_FRAMES], usize) {
    let mut frames = [core::ptr::null_mut(); TOP_FRAMES];
    let count = if has_capture_test() != 0 {
        capture_test(frames.as_mut_ptr(), TOP_FRAMES as u32) as usize
    } else {
        stack::capture(0, &mut frames)
    };
    (frames.map(|frame| frame as usize), count)
}

/// Borrow the immutable prefix from the table the native tests inspect.
pub fn prefix(index: usize) -> &'static [u8] {
    slice(prefix_bytes(index), prefix_len(index) as usize)
}

/// Compare pinned code in place, without a guarded read through the gate's pin view.
pub fn matches(at: Address, bytes: &[u8]) -> bool {
    mem::image_slice(at.as_c(), bytes.len()) == bytes
}

/// Read the five bytes of one expected jump.
pub fn patch_bytes(index: usize) -> [u8; PATCH] {
    get(patch_at(index).cast())
}

/// Publish the opcode before the displacement.
pub fn set_patch(index: usize, bytes: [u8; PATCH]) {
    let patch = slice_mut(patch_at(index), PATCH);
    patch[0] = bytes[0];
    patch[1..].copy_from_slice(&bytes[1..]);
}

/// The C page pointer remains visible to the tests across a restore.
pub fn page() -> Option<CodePage<PAGE>> {
    CodePage::from_c(page_start().as_c())
}

/// Retain the allocation even if the subsequent write session fails.
pub fn keep_page(page: CodePage<PAGE>) {
    set_page(page.as_c());
}

/// The shared freezer owns each handle until thaw.
pub fn frozen_thread(i: u32) -> Option<Handle> {
    Handle::from_raw(frozen_handle(i))
}

/// The caller only has to supply storage for bytes actually touched by an overlapping entry.
fn unpatch(source: usize, copy: *mut c_void, bytes: usize) {
    copies_restore::unpatch(source, bytes, |offset, length| {
        assert!(!copy.is_null(), "scope pin copy");
        slice_mut(copy.cast::<u8>().wrapping_add(offset), length)
    });
}

x4::c_api! {
    module "core/scope_flags" prefix x4scf;
    functions {
        #[hook] fn scf_camera(a: Opaque, b: Opaque, c: Opaque, d: u64) -> u64 =
            entries_apply::plain(CAMERA, PlainArgs(a, b, c, d));
        #[hook] fn scf_cache(a: Opaque, b: u64, c: f64, d: u64) -> u64 =
            entries_apply::cache(CacheArgs(a, b, c, d));
        #[hook] fn scf_render(a: Opaque, b: Opaque, c: Opaque, d: u64) -> u64 =
            entries_apply::plain(RENDER, PlainArgs(a, b, c, d));
        fn scf_wrapper(i: c_uint) -> *mut c_void = wrapper(i as usize).as_c().cast_mut();
        fn scf_quick(query: c_uint) -> c_uint = queries_resolve::quick(query as usize);
        fn scf_compare(query: c_uint, walk: c_uint, flags: c_uint) =
            queries_resolve::compare(query, walk, flags);
        fn scf_frame_top() = thread_verify::frame_top();
        fn scf_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(copies_restore::overlaps(source as usize, bytes));
        fn scf_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch(source as usize, copy, bytes);
        fn scf_stride(i: c_uint) -> *mut u8 = hooks_install::stride(i).as_c();
        fn scf_owned() -> c_int = flag(hooks_restore::owned());
        fn scf_check() = hooks_restore::check();
        fn scf_restore() = hooks_restore::restore();
        fn scf_arm(requested: c_int) -> c_int = flag(hooks_install::arm(requested));
        fn scf_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, |r| {
            status_write::write(r);
        });
    }
    lua {
        lua_scope_flags = lua_export::configure;
        lua_scope_flags_status = lua_export::status;
    }
    imports {
        fn thread_id() -> c_ulong = "scf_thread()";
        fn ui_thread() -> c_ulong = "ui_thread_move";
        fn replay_installed() -> c_int = "uirep_installed";
        fn accept_ui() -> c_int = "accept_ui()";
        fn running() -> c_int = "stats.active";
        fn pin_failed(rva: c_uint) = "(pin_failed_rva = rva)";
        fn stage(value: CText) = "(scf_stage = value)";
        fn stage_text() -> CText = "scf_stage";
        fn page_start() -> Address = "scf_page";
        fn set_page(p: *mut u8) = "(scf_page = p)";
        fn prefix_bytes(i: usize) -> *const u8 = "scf_hooks[i].bytes";
        fn prefix_len(i: usize) -> c_uint = "scf_hooks[i].prefix";
        fn patch_at(i: usize) -> *mut u8 = "scf_patched[i]";
        fn original(i: usize) -> Address = "(void *)scf_original[i]";
        fn set_original(i: usize, address: Address) = "(scf_original[i] = (scf_fn)address)";
        fn freeze() -> c_int = "pmath_freeze()";
        fn thaw() = "pmath_thaw()";
        fn frozen_count() -> c_uint = "pmath_frozen_count";
        fn frozen_handle(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
        fn any() -> c_long = "scf_any";
        fn publish(value: c_long) = "InterlockedExchange(&scf_any, value)";
        fn has_capture_test() -> c_int = "scf_capture_test != NULL";
        fn capture_test(frames: *mut *mut c_void, capacity: c_uint) -> u16 =
            "scf_capture_test(frames, capacity)";
        fn depth(i: usize) -> c_long = "scf_depth[i]";
        fn enter(i: usize) = "++scf_depth[i]";
        fn leave(i: usize) = "--scf_depth[i]";
        fn clear_depth(i: usize) = "(scf_depth[i] = 0)";
        fn entries(i: usize) -> i64 = "scf_enters[i]";
        fn count_entry(i: usize) = "++scf_enters[i]";
        fn clear_entries(i: usize) = "(scf_enters[i] = 0)";
        fn asked(i: usize) -> i64 = "scf_asked[i]";
        fn count_question(i: usize) = "InterlockedIncrement64(&scf_asked[i])";
        fn spared(i: usize) -> i64 = "scf_spared[i]";
        fn count_spared(i: usize) -> i64 = "++scf_spared[i]";
        fn compared(i: usize) -> i64 = "scf_compared[i]";
        fn count_comparison(i: usize) = "++scf_compared[i]";
        fn clear_counts(i: usize) = "(scf_asked[i] = scf_spared[i] = scf_compared[i] = 0)";
        fn yes() -> i64 = "scf_active_yes";
        fn count_yes() -> i64 = "++scf_active_yes";
        fn yes_compared() -> i64 = "scf_active_compared";
        fn count_yes_compared() = "++scf_active_compared";
        fn fail() = "InterlockedIncrement64(&scf_failures)";
        fn failures() -> i64 = "InterlockedCompareExchange64(&scf_failures, 0, 0)";
        fn clear_failures() = "(scf_failures = 0)";
        fn record_tick() = "(scf_last.tick = stats.issued)";
        fn record_query(value: c_uint) = "(scf_last.query = value)";
        fn record_walk(value: c_uint) = "(scf_last.walk = value)";
        fn record_flags(value: c_uint) = "(scf_last.flags = value)";
        fn last_tick() -> u64 = "scf_last.tick";
        fn last_query() -> c_uint = "scf_last.query";
        fn last_walk() -> c_uint = "scf_last.walk";
        fn last_flags() -> c_uint = "scf_last.flags";
        fn clear_last() = "memset(&scf_last, 0, sizeof(scf_last))";
    }
    c_vars {
        installed: c_int = "scf_installed";
        restored: c_int = "scf_restored";
        mode: c_int = "scf_mode";
        intact: c_int = "scf_intact";
        ready: c_ulong = "scf_ready";
        busy: c_uint = "scf_busy";
        top_tries: c_uint = "scf_top_tries";
        active: c_int = "scf_active";
    }
    constants {
        SCF_CAMERA = CAMERA;
        SCF_CACHE = CACHE;
        SCF_RENDER = RENDER;
        SCF_HOOKS = HOOKS;
        SCF_Q_VIEW = VIEW_QUERY;
        SCF_Q_CACHE = CACHE_QUERY;
        SCF_QUERIES = QUERIES;
        SCF_ON = ON;
        SCF_VERIFY = VERIFY;
        SCF_WALK = WALK;
        SCF_PAGE = PAGE;
        SCF_STRIDE = STRIDE;
        SCF_STUB = STUB;
        SCF_CHECK_EVERY = CHECK_EVERY;
        SCF_TOP_FRAMES = TOP_FRAMES;
    }
    c_includes {
        "core/scope_flags/c_kept.h";
    }
}
