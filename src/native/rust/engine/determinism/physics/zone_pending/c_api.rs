//! The pilot page and the counters reset by C tests stay in the C unit.
use x4::c::{CRITICAL_SECTION, c_char, c_int, flag};
use x4::patch::CodePage;
use x4::{Address, CText, Row};

use super::state::SITES;
use super::{event_guard, lock_take, lua_export, sites_restore, status_write, stub_write, x4_needs};

/// Size of the page shared with the pilot slots.
pub const PAGE_BYTES: usize = 4096;

/// Get the shared page, creating it only on the first request.
pub fn slots_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(slots_page_c())
}

/// Compare and replace only the first five bytes, even when the expected call has six.
pub fn swap_call(site: u32, expected: &[u8], value: &[u8]) -> bool {
    swap_call_c(site, expected.as_ptr(), value.as_ptr()) != 0
}

x4::c_api! {
    module "determinism/physics/zone_pending" prefix x4zpnd;
    functions {
        fn zpend_enter(lock: *mut CRITICAL_SECTION, caller: *const u8) -> c_int =
            flag(lock_take::enter(Address::new(lock as usize), Address::new(caller as usize)));
        fn zpend_restore() = sites_restore::restore();
        fn zpend_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::status(&mut Row::begin_c(out, capacity));
        fn zpend_event_guard_install() -> c_int = flag(event_guard::install());
        fn zpend_event_guard_restore() = event_guard::restore();
        fn zpend_event_guard_in_body_pass() -> c_int = flag(event_guard::in_frame_body_pass());
        fn zpend_event_guard_mask() -> u32 = event_guard::installed_mask();
        fn zpend_event_guard_flushes() -> u64 = event_guard::flush_count();
        fn zpend_event_guard_offthread() -> u64 = event_guard::offthread_count();
    }
    lua {
        lua_zone_pending = lua_export::arm;
        lua_zone_pending_status = lua_export::status;
    }
    imports {
        fn native_base() -> Address = "pnat_base";
        fn slots_page_c() -> *mut u8 = "pslot_page ? pslot_page : (pslot_page = pslot_alloc_page())";
        fn pass_pinned() -> c_int = "hash_ok(X4P(ZPEND_FN), ZPEND_FN_SIZE, ZPEND_FN_SHA)";
        fn enter_address() -> Address = "(unsigned char *)zpend_enter";
        fn swap_call_c(site: u32, expected: *const u8, value: *const u8) -> c_int =
            "pview_cas(site, expected, value, 5)";
        fn set_reason(why: CText) = "zpend_why = why";
        fn reason() -> CText = "zpend_why";
        fn count_call() = "InterlockedIncrement64(&zpend_calls)";
        fn count_wait() = "InterlockedIncrement64(&zpend_waited)";
        fn count_loss() = "InterlockedIncrement64(&zpend_lost)";
        fn count_nested() = "InterlockedIncrement64(&zpend_nested)";
        fn count_other() = "InterlockedIncrement64(&zpend_other)";
        fn calls() -> i64 = "zpend_calls";
        fn waited() -> i64 = "zpend_waited";
        fn lost() -> i64 = "zpend_lost";
        fn nested() -> i64 = "zpend_nested";
        fn other() -> i64 = "zpend_other";
    }
    constants {
        ZPEND_SITES = SITES;
        ZPEND_FN = x4_needs::PASS;
        ZPEND_FRAME_CALL = x4_needs::FRAME_CALL;
        ZPEND_FRAME_RETURN = x4_needs::FRAME_RETURN;
        ZPEND_IMPORT = x4_needs::TRY_ENTER;
        ZPEND_STUB = stub_write::STUB;
        ZPEND_WAIT_MS = lock_take::WAIT_MS;
        PVIEW_PAGE = PAGE_BYTES;
    }
}
