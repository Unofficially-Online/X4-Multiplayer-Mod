//! What the C unit sees of the conversation cancel while C code still reads it (tools/dev/rust_shell.py), and what
//! it asks of C: the image, the session's figures, the owner of now, the entry's hash pin and the two tables the
//! tests read (conversation_cancel/c_shared.h).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::{Address, CText, data};

use super::cancels_resolve::{page_asked, resolve_cancel, resolve_rule};
use super::state::STATE;
use super::types::{HEAD, KEYS, KINDS, OUTCOMES, PAGE_STEPS, PATCHED, PHASES, SITES, STUB, TRAMPOLINE};
use super::{dialog_apply, entry_install, entry_restore, entry_verify, pins_verify, x4_needs};

/// C's site count as an array bound.
const CVC_SITES: usize = SITES;
/// C's capture phase count as an array bound.
const CVC_PHASES: usize = PHASES;

/// The cancel's entry (CVC_ENTRY: ConversationManager::CancelConversation).
pub fn entry_rva() -> u32 {
    data::conversation_manager::proposed::function::CANCEL.rva
}

/// view_points' compare-and-swap of five bytes at the entry (view_cas_bytes, outside the patch registry).
pub fn swap_entry_bytes(expected: &[u8; PATCHED], value: &[u8; PATCHED]) -> bool {
    view_cas_bytes_c(entry_rva(), expected, value) != 0
}

/// The entry's first bytes (the C table cvc_head).
pub fn head() -> [u8; HEAD] {
    let mut bytes = [0u8; HEAD];
    memory_copy(bytes.as_mut_ptr(), head_bytes(), HEAD);
    bytes
}

x4::c_api! {
    module "presentation/ui/replay/conversation_cancel" prefix x4cvc;
    state {
        cvc_installed: c_int = STATE.installed;
        cvc_why: CText = STATE.why;
        cvc_original_test: Option<extern "C" fn(Opaque, u8) -> u8> = STATE.original_test;
        cvc_kept: Volatile<i64> = STATE.kept;
        cvc_refused: Volatile<i64> = STATE.refused;
        cvc_passed: Volatile<i64> = STATE.passed;
        cvc_sent: Volatile<i64> = STATE.sent;
        cvc_site_hits: [Volatile<i64>; CVC_SITES] = STATE.sites;
        cvc_phase_hits: [Volatile<i64>; CVC_PHASES] = STATE.phases;
        cvc_dialog: [Volatile<i64>; 12] = STATE.dialog;
        cvc_page_until: u64 = STATE.page_until;
        cvc_page_kept: Volatile<i64> = STATE.page_kept;
        cvc_skip_applied: Volatile<i64> = STATE.applied;
        cvc_skip_refused: Volatile<i64> = STATE.skipped;
        cvc_dialog_ptr: Option<extern "C" fn(c_int)> = STATE.handler;
        cvc_conv_current_test: Option<extern "C" fn() -> c_int> = STATE.current;
    }
    functions {
        fn cvc_dialog_key(handler: *const c_void, id: c_int) -> c_int =
            flag(dialog_apply::key(handler as usize, id));
        fn cvc_skipline_apply() -> c_int = flag(dialog_apply::skip());
        fn cvc_counts_reset() = dialog_apply::reset();
        fn cvc_status_more(out: *mut c_char, cap: usize) -> c_int = row(out, cap, dialog_apply::status);
        fn cvc_install() -> c_int = flag(entry_install::install());
        fn cvc_intact() -> c_int = flag(entry_verify::verify_intact());
        fn cvc_restore() = entry_restore::restore();
        fn cvc_pins() -> c_int = flag(pins_verify::verify_pins());
        fn cvc_page_asked() = page_asked();
        fn cvc_rule(ret_rva: usize) -> c_int = resolve_rule(ret_rva);
        fn cvc_dispatch(ret_rva: usize, manager: *mut c_void, force: u8) -> u8 = resolve_cancel(ret_rva, Opaque::of_value(manager as usize), force);
    }
    imports {
        fn capture_now() -> c_int = "uirep_capture_now()";
        fn in_dispatch() -> c_int = "uirep_dispatch_depth > 0";
        fn in_probe() -> c_int = "InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0";
        fn in_ui() -> c_int = "uirep_ui_depth > 0";
        fn in_presentation() -> c_int = "pres_open != 0";
        fn armed() -> c_int = "cvo_armed";
        fn conversation(state: &mut c_int, current: &mut c_int) -> c_int = "uimis_conv_state(state, current)";
        fn send_kind(kind: c_uint) -> c_int = "uimis_send_dialog(kind)";
        fn dialog_pin() -> c_int = "hash_ok(X4B(image, CVC_DIALOG), CVC_DIALOG_SIZE, CVC_DIALOG_SHA)";
        fn image_base() -> Address = "image";
        fn session_active() -> u32 = "stats.active";
        fn step_now() -> u64 = "stats.issued";
        fn own_slot() -> u32 = "stats.slot";
        fn ui_thread() -> c_uint = "ui_thread";
        fn owner_now() -> c_uint = "cvo_owner_now()";
        fn entry_pin_holds() -> c_int = "hash_ok(X4P(CVC_ENTRY), CONV_CANCEL_SIZE, CONV_CANCEL_SHA)";
        fn site_rva(which: c_uint) -> c_uint = "cvc_sites[which]";
        fn head_bytes() -> *const u8 = "cvc_head";
        fn view_cas_bytes_c(rva: c_uint, expected: &[u8; 5], value: &[u8; 5]) -> c_int = "view_cas_bytes(rva, *expected, *value, 5)";
        fn memory_copy(to: *mut u8, from: *const u8, size: usize) = "(void)memcpy(to, from, size)";
        fn cancel_hook() -> Address = "(unsigned char *)(void *)cvc_cancel";
    }
    constants {
        CVC_DIALOG = x4_needs::DIALOG;
        CVC_DIALOG_SIZE = x4_needs::DIALOG_SIZE;
        CVC_ID_BACK = x4_needs::BACK;
        CVC_ID_CLOSE = x4_needs::CLOSE;
        CVC_ID_SKIPLINE = x4_needs::SKIP;
        CVC_DIALOG_KEYS = KEYS;
        CVC_OUTCOMES = OUTCOMES;
        CVC_PAGE_STEPS = PAGE_STEPS;
        CVC_PHASES = PHASES;
        UIMIS_C_BACK = KINDS[0];
        UIMIS_C_CANCEL = KINDS[1];
        UIMIS_C_SKIPLINE = KINDS[2];
        CVC_ENTRY = data::conversation_manager::proposed::function::CANCEL.rva;
        CVC_HEAD = HEAD;
        CVC_SITES = SITES;
        CVC_STUB = STUB;
        CVC_TRAMPOLINE = TRAMPOLINE;
    }
    c_includes {
        // Kept C part: the stub's target cvc_cancel reads its return address (CORE-REQUESTS.md, ui-a block
        // "return_address_hook! entries are always live") and calls the Rust cvc_dispatch.
        "presentation/ui/replay/conversation_cancel/c_kept.h";
    }
}
