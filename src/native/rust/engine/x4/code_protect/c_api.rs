//! The single C page table, counter and lock accesses, and Windows calls made beneath the macro.
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

use ::x4::c::{put, row};
use crate::win_ffi::c_ulong;

use super::access_check::{
    EXECUTE, EXECUTE_READ, EXECUTE_READ_WRITE, EXECUTE_WRITE_COPY, GUARD, INVALID_ADDRESS, NO_ACCESS,
    READ_ONLY, READ_WRITE, RUN, WRITE, WRITE_COPY,
};
use super::pages_track::{KEPT, PAGES, find};
use super::status_write::{PATH_BYTES, status};
use super::{lua_export, request_apply};

/// A committed region's current protection and first address beyond its end.
pub fn query(page: usize) -> Option<(u32, usize)> {
    let mut protect = 0;
    let mut end = 0;
    (query_c(page, &mut protect, &mut end) != 0).then_some((protect, end))
}

/// Apply a protection through the original C adapter, including any underlying test replacement.
pub fn set(page: usize, protect: u32) -> Option<()> {
    (set_c(page, protect) != 0).then_some(())
}

/// Count a request passed down unchanged, including the original pointers.
pub fn pass(address: usize, size: usize, protect: u32, old: usize) -> i32 {
    passed();
    pass_c(address as *mut c_void, size, protect, old as *mut c_ulong)
}

/// A tracked request writes the caller's word only on complete success.
pub fn tell(old: usize, value: u32) {
    put(old as *mut c_ulong, value);
}

/// Copy the two arrays in order while the lock is held.
pub fn raised_locations() -> ([usize; KEPT], [usize; KEPT]) {
    let mut pages = [0; KEPT];
    let mut callers = [0; KEPT];
    copy_pages(pages.as_mut_ptr());
    copy_callers(callers.as_mut_ptr());
    (pages, callers)
}

/// Resolve a nonzero address through the original ANSI Windows calls.
pub fn module(address: usize, path: &mut [u8; PATH_BYTES]) -> Option<(usize, usize)> {
    if address == 0 {
        return None;
    }
    let mut n = 0;
    let base = module_c(address, path.as_mut_ptr().cast(), &mut n);
    (base != 0).then_some((base, n as usize))
}

::x4::c_api! {
    module "x4/code_protect" prefix x4cprot;
    functions {
        fn cprot_apply(address: *mut c_void, size: usize, protect: c_ulong, old: *mut c_ulong,
            caller: usize) -> c_int =
            request_apply::apply(address as usize, size, protect, old as usize, caller);
        fn cprot_find(page: usize) -> *mut Page = find(page).map_or(ptr::null_mut(), |i| record(i));
        fn code_protect_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
    }
    lua {
        lua_code_protect_status = lua_export::status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn enter() = "cprot_enter()";
        fn leave() = "cprot_leave()";
        fn query_c(page: usize, protect: *mut c_ulong, end: *mut usize) -> c_int =
            "cprot_query(page, protect, end)";
        fn set_c(page: usize, protect: c_ulong) -> c_int = "cprot_set(page, protect)";
        fn pass_c(address: *mut c_void, size: usize, protect: c_ulong, old: *mut c_ulong) -> c_int =
            "cprot_passthrough(address, size, protect, old)";
        fn module_c(address: usize, path: *mut c_char, n: *mut c_ulong) -> usize =
            "cprot_module(address, path, n)";
        fn count() -> c_uint = "cprot_count";
        fn maximum() -> c_uint = "cprot_max_writers";
        fn set_maximum(n: c_uint) = "(void)(cprot_max_writers = n)";
        fn record(i: c_uint) -> *mut Page = "&cprot_pages[i]";
        fn page_at(i: c_uint) -> usize = "cprot_pages[i].page";
        fn original(i: c_uint) -> c_ulong = "cprot_pages[i].original";
        fn writers(i: c_uint) -> c_uint = "cprot_pages[i].writers";
        fn add_writer(i: c_uint) = "(void)++cprot_pages[i].writers";
        fn remove_writer(i: c_uint) = "(void)--cprot_pages[i].writers";
        fn reserve() -> c_uint = "cprot_count++";
        fn set_page(i: c_uint, page: usize) = "(void)(cprot_pages[i].page = page)";
        fn set_original(i: c_uint, was: c_ulong) = "(void)(cprot_pages[i].original = was)";
        fn set_writers(i: c_uint, n: c_uint) = "(void)(cprot_pages[i].writers = n)";
        fn swap_remove(i: c_uint) = "(void)(cprot_pages[i] = cprot_pages[--cprot_count])";
        fn save_page(i: c_uint, page: usize) = "(void)(cprot_raised_page[i] = page)";
        fn save_caller(i: c_uint, caller: usize) = "(void)(cprot_raised_by[i] = caller)";
        fn copy_pages(out: *mut usize) = "(void)memcpy(out, cprot_raised_page, sizeof(cprot_raised_page))";
        fn copy_callers(out: *mut usize) = "(void)memcpy(out, cprot_raised_by, sizeof(cprot_raised_by))";
        fn called() = "(void)InterlockedIncrement64(&cprot_calls)";
        fn passed() = "(void)InterlockedIncrement64(&cprot_passed)";
        fn opened() = "(void)InterlockedIncrement64(&cprot_opened)";
        fn joined() = "(void)InterlockedIncrement64(&cprot_joined)";
        fn left() = "(void)InterlockedIncrement64(&cprot_left)";
        fn closed() = "(void)InterlockedIncrement64(&cprot_closed)";
        fn bump_raised() -> i64 = "InterlockedIncrement64(&cprot_raised)";
        fn untracked() = "(void)InterlockedIncrement64(&cprot_untracked)";
        fn failed() = "(void)InterlockedIncrement64(&cprot_failed)";
        fn calls() -> i64 = "cprot_calls";
        fn passes() -> i64 = "cprot_passed";
        fn opens() -> i64 = "cprot_opened";
        fn joins() -> i64 = "cprot_joined";
        fn leaves() -> i64 = "cprot_left";
        fn closes() -> i64 = "cprot_closed";
        fn raised() -> i64 = "cprot_raised";
        fn untracked_count() -> i64 = "cprot_untracked";
        fn failures() -> i64 = "cprot_failed";
    }
    constants {
        CPROT_PAGES = PAGES;
        CPROT_KEPT = KEPT;
        CPROT_RUN = RUN;
        CPROT_WRITE = WRITE;
        PAGE_NOACCESS = NO_ACCESS;
        PAGE_READONLY = READ_ONLY;
        PAGE_READWRITE = READ_WRITE;
        PAGE_WRITECOPY = WRITE_COPY;
        PAGE_EXECUTE = EXECUTE;
        PAGE_EXECUTE_READ = EXECUTE_READ;
        PAGE_EXECUTE_READWRITE = EXECUTE_READ_WRITE;
        PAGE_EXECUTE_WRITECOPY = EXECUTE_WRITE_COPY;
        PAGE_GUARD = GUARD;
        ERROR_INVALID_ADDRESS = INVALID_ADDRESS;
        MAX_PATH = PATH_BYTES;
    }
    c_includes {
        "x4/code_protect/b5.h";
        "x4/code_protect/c_kept_macro.h";
    }
    opaque {
        type cprot_page = Page;
    }
}
