//! The thunk page: one page within rel32 reach of the frame call, searched outward from it in 64 KiB steps
//! (at each distance below, then above), prepared while writable, then read and execute only. The four
//! Windows calls come as C passes them: make_thunk's are Windows' own, asked of C (a test program's
//! VirtualProtect and VirtualAlloc stand-ins apply there); x4/tests/test_thunk_page.h passes its own protect,
//! flush and free.
use core::ffi::c_void;

use x4::c::{Opaque, c_int};
use crate::win_ffi::c_ulong;
use x4::{Address, image};

use super::c_api;
use super::types::{
    CALL_RVA, MEM_COMMIT_RESERVE, MEM_RELEASE, PAGE_EXECUTE_READ, PAGE_READWRITE, THUNK_PAGE_SIZE,
};

/// C's thunk_allocate_fn (VirtualAlloc's type).
pub type Allocate = Option<extern "C" fn(Opaque, usize, c_ulong, c_ulong) -> Opaque>;
/// C's thunk_protect_fn (VirtualProtect's type).
pub type Protect = Option<extern "C" fn(Opaque, usize, c_ulong, *mut c_ulong) -> c_int>;
/// C's thunk_flush_fn (FlushInstructionCache's type).
pub type Flush = Option<extern "C" fn(Opaque, *const c_void, usize) -> c_int>;
/// C's thunk_free_fn (VirtualFree's type).
pub type Release = Option<extern "C" fn(Opaque, usize, c_ulong) -> c_int>;

/// The search's step and the alignment of its start (Windows' allocation granularity).
const STEP: usize = 65536;
/// The search stops before this distance (inside rel32's reach).
const REACH: usize = 0x7000_0000;

/// The four Windows calls of one search (C never passes NULL; a NULL one finds no page).
pub struct PageCalls {
    /// Reserves and commits the candidate page.
    pub allocate: Allocate,
    /// Makes the prepared page read and execute only.
    pub protect: Protect,
    /// Flushes the page from the instruction cache.
    pub flush: Flush,
    /// Frees a page that could not be made ready.
    pub release: Release,
}

/// C's make_thunk_using: the first granted page prepared, made RX, flushed and checked (freed and NULL when
/// one of those failed); NULL when no candidate within reach was granted.
pub fn make_thunk_using(calls: &PageCalls) -> Address {
    let (Some(allocate), Some(protect), Some(flush), Some(release)) =
        (calls.allocate, calls.protect, calls.flush, calls.release)
    else {
        return Address::NULL;
    };
    let at = image::address(CALL_RVA).value() & !(STEP - 1);
    let mut distance = STEP;
    while distance < REACH {
        for candidate in [at.wrapping_sub(distance), at.wrapping_add(distance)] {
            let page =
                allocate(Opaque::of_value(candidate), THUNK_PAGE_SIZE, MEM_COMMIT_RESERVE, PAGE_READWRITE);
            if page.is_null() {
                continue;
            }
            let address = Address::new(page.value());
            let mut old: c_ulong = 0;
            let ready = c_api::thunk_prepare_page(address)
                && protect(page, THUNK_PAGE_SIZE, PAGE_EXECUTE_READ, &mut old) != 0
                && flush(c_api::current_process_c(), address.as_c().cast_const().cast(), THUNK_PAGE_SIZE)
                    != 0
                && c_api::thunk_page_rx(address);
            if !ready {
                let _ = release(page, 0, MEM_RELEASE);
                return Address::NULL;
            }
            return address;
        }
        distance += STEP;
    }
    Address::NULL
}

/// C's make_thunk: the search with Windows' own calls.
pub fn make_thunk() -> Address {
    make_thunk_using(&PageCalls {
        allocate: c_api::api_allocate_c(),
        protect: c_api::api_protect_c(),
        flush: c_api::api_flush_c(),
        release: c_api::api_release_c(),
    })
}
