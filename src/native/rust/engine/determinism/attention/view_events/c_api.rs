//! What the C unit sees of view events while C code still reads it (gate.c, the tests), and what the module
//! asks of its C neighbours: the pinned site table (view_events/types.h), the slots' near page and pilot
//! present's call-site install (players/slots), the pins' hash.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{event_base, event_source};
use x4::hook::Code;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{events_filter, lua_export, module_arm, sites_restore, status_write};

/// C's VEV_KINDS by its C name (an array length).
const VEV_KINDS: usize = KINDS;
/// The filter's stub on the slots' near page, after the door trampoline (pilot_slots' page layout).
const STUB_OFFSET: c_uint = 0xfc0;

/// X4's PostEvent(source, event, time, immediate) (C's vev_post_fn).
pub type PostFn = extern "C" fn(*mut u8, *mut u8, f64, u8) -> usize;
/// An event's deleting destructor(this, flags) (C's vev_dtor_fn).
pub type DestructorFn = extern "C" fn(*mut c_void, c_uint) -> *mut c_void;

x4::c_api! {
    module "determinism/attention/view_events" prefix x4vev;
    state {
        vev_native_post: Option<extern "C" fn(*mut u8, *mut u8, f64, u8) -> usize> = STATE.native_post;
        vev_native_dtor: Option<extern "C" fn(*mut c_void, c_uint) -> *mut c_void> = STATE.native_destructor;
        vev_base: Address = STATE.base;
        vev_on: Volatile<c_long> = STATE.on;
        vev_installed: c_int = STATE.installed;
        vev_why: CText = STATE.why;
        vev_patched: [[u8; 5]; VEV_KINDS] = STATE.patched;
        vev_dropped: [Volatile<i64>; VEV_KINDS] = STATE.dropped;
        vev_passed: Volatile<i64> = STATE.passed;
    }
    functions {
        fn vev_post(source: *mut u8, event: *mut u8, time: f64, immediate: u8) -> usize =
            events_filter::post_filter(Address::new(source as usize), Address::new(event as usize), time, immediate);
        fn vev_arm() -> c_int = flag(module_arm::module_arm());
        fn vev_restore() = sites_restore::sites_restore();
        fn vev_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
    }
    lua {
        lua_view_events = lua_export::view_events;
        lua_view_events_status = lua_export::view_events_status;
    }
    imports {
        fn issued_tick() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn native_base() -> Address = "pnat_base";
        fn accept_ui() -> c_int = "accept_ui()";
        fn site_rva_c(kind: c_uint) -> u32 = "vev_sites[kind].site";
        fn site_vtable_c(kind: c_uint) -> u32 = "vev_sites[kind].vtable";
        fn site_sha_c(kind: c_uint) -> CText = "vev_sites[kind].sha";
        fn pin_hash_ok_c(at: Address, size: u32, sha: CText) -> c_int = "hash_ok(at, size, sha)";
        fn slots_page_ready_c() -> c_int = "(pslot_page || (pslot_page = pslot_alloc_page())) ? 1 : 0";
        fn site_install_c(site: u32, target: u32, stub: c_uint, wrapper: *const c_void, patched: *mut u8) -> c_int =
            "pres_site_install(site, target, stub, (void *)wrapper, patched)";
        fn site_uninstall_c(site: u32, target: u32, patched: *mut u8) -> c_int =
            "pres_site_uninstall(site, target, patched)";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        VEV_KINDS = KINDS;
        VEV_PIN_BEFORE = PIN_BEFORE_BYTES;
        VEV_PIN_SIZE = PIN_BYTES;
        VEV_STUB = STUB_OFFSET;
        VEV_POST = event_source::function::POST_EVENT.rva;
        VEV_POST_SIZE = event_source::function::POST_EVENT.size;
        VEV_DTOR = event_base::proposed::function::DELETE.rva;
    }
}

/// The filter as X4's PostEvent call sites reach it: the filter under its C name.
fn filter_code() -> Code {
    Code::of::<PostFn>(c_functions::vev_post)
}

/// The RVA (9.00) of the view switch call site of `kind` (C's vev_sites[kind].site).
pub fn site_rva(kind: usize) -> u32 {
    site_rva_c(kind as c_uint)
}

/// The RVA (9.00) of the event vtable of `kind` (C's vev_sites[kind].vtable).
pub fn site_vtable(kind: usize) -> u32 {
    site_vtable_c(kind as c_uint)
}

/// The pin of the site window of `kind` (C's vev_sites[kind].sha).
pub fn site_sha(kind: usize) -> CText {
    site_sha_c(kind as c_uint)
}

/// C's hash_ok over `size` bytes at `at` in place.
pub fn pin_hash_ok(at: Address, size: u32, sha: CText) -> bool {
    pin_hash_ok_c(at, size, sha) != 0
}

/// The slots' near page exists, allocated now when it did not (C's pslot_page || pslot_alloc_page()).
pub fn slots_page_ready() -> bool {
    slots_page_ready_c() != 0
}

/// Where the install keeps the original call bytes of `kind` (C's vev_patched[kind]).
fn patched_bytes(kind: usize) -> *mut u8 {
    STATE.patched.as_ptr().cast::<[u8; 5]>().wrapping_add(kind).cast::<u8>()
}

/// Point the call site of `kind` at the filter through its stub (C's pres_site_install): true when done.
pub fn site_install(kind: usize) -> bool {
    let target = event_source::function::POST_EVENT.rva;
    site_install_c(site_rva(kind), target, STUB_OFFSET, filter_code().as_c(), patched_bytes(kind)) != 0
}

/// Put X4's call back at the site of `kind` (C's pres_site_uninstall): true when done.
pub fn site_uninstall(kind: usize) -> bool {
    site_uninstall_c(site_rva(kind), event_source::function::POST_EVENT.rva, patched_bytes(kind)) != 0
}

/// Release a view event as PostEvent releases a dispatched one (C's vev_native_dtor(event, 1); unchecked in C).
pub fn event_release(event: Address, flags: u32) {
    let destructor = STATE.native_destructor.get().expect("vev_native_dtor");
    let _ = destructor(event.value() as *mut c_void, flags);
}

/// X4's PostEvent (C's vev_native_post(...); unchecked in C).
pub fn event_post(source: Address, event: Address, time: f64, immediate: u8) -> usize {
    let post = STATE.native_post.get().expect("vev_native_post");
    post(source.value() as *mut u8, event.value() as *mut u8, time, immediate)
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}
