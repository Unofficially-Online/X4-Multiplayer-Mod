//! What the C unit sees of the UI guard while C code still reads it (tools/dev/rust_shell.py), and what it asks
//! of C: the table selected by tests, our code near X4's image, build-specific prefixes, the UI
//! replay's state, the probe frame, pilot_stock_view's compare-and-swap, the pins, Lua's tolstring.
use core::ffi::{c_char, c_int, c_uint};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::state::CText;
use x4::{Address, Row};

use super::super::ui_guard_table::{self, Entry};
use super::state::STATE;
use super::types::{
    ALL_GROUPS, ARG_TEXT, ARGS_NONE, ARGS_SIGNAL, ARGS_TEXT, ARGS_UI_EVENT, ENTRIES, GROUPS, JUMP_BYTES,
    KIND_FFI, KIND_LUA, MAX, PIN_WHY_BYTES, RET_STRING, RET_STRUCT, RET_ZERO, RING, STUB, WAIT_ARMED,
    WAIT_OFF, WAIT_ON, WAIT_OVER,
};
use super::{
    args_read, calls_resolve, claims_set, guard_arm, hooks_count, hooks_install, hooks_restore, hooks_verify,
    lua_export, passes_resolve, pins_verify, status_write, wait_resolve,
};

/// A claiming family's handler (uiguard_claim_handler): 1 = handled, `*ret` its answer.
pub type ClaimHandler = extern "C" fn(c_uint, *const u64, *mut u64) -> c_int;
/// Lua's lua_tolstring as the guard calls it (uiguard_lua_string).
pub type LuaStringFn = extern "C" fn(Opaque, c_int, *mut usize) -> *const c_char;

/// A claimed entry's handler asked about this call: true when it handled it, `value` its answer.
pub fn call_claim(handler: ClaimHandler, index: u32, frame: Address, value: &mut u64) -> bool {
    handler(index, frame.value() as *const u64, value) != 0
}

/// Lua argument `index` of the call's Lua state through lua_tolstring: its bytes, None when it is no text.
pub fn lua_text(lua_string: LuaStringFn, lua: Opaque, index: c_int) -> Option<&'static [u8]> {
    let mut length = 0usize;
    let text = lua_string(lua, index, &mut length);
    if text.is_null() { None } else { Some(refer_slice(text.cast::<u8>(), length)) }
}

/// The pin refusal's text as C's `const char *`.
pub fn pin_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; PIN_WHY_BYTES], _>(&STATE.pin_why_text).cast::<c_char>())
}

/// Use the generated entries unless C has substituted a table. Test rows may change between reads.
fn with_entry<T>(index: u32, read: impl FnOnce(&Entry) -> T) -> T {
    let entries = ui_guard_table::ENTRIES;
    let table = selected_table(entries.as_ptr());
    let i = index as usize;
    if table == entries.as_ptr() { read(&entries[i]) } else { read(&refer_slice(table, i + 1)[i]) }
}

/// Name of the selected export or Lua global.
pub fn entry_name(index: u32) -> CText {
    with_entry(index, |e| e.name)
}

/// Entry point in the original build.
pub fn entry_rva(index: u32) -> u32 {
    with_entry(index, |e| e.rva)
}

/// Whether the entry is an export or a Lua function.
pub fn entry_kind(index: u32) -> u8 {
    with_entry(index, |e| e.kind)
}

/// Group bit index for the guard's selection.
pub fn entry_group(index: u32) -> u32 {
    with_entry(index, |e| u32::from(e.group))
}

/// Mask of replay families that cover this entry.
pub fn entry_covered(index: u32) -> u32 {
    with_entry(index, |e| u32::from(e.covered))
}

/// Kind of answer a refusal returns.
pub fn entry_ret(index: u32) -> u8 {
    with_entry(index, |e| e.ret)
}

/// Size of a refusal's output record.
pub fn entry_size(index: u32) -> u8 {
    with_entry(index, |e| e.size)
}

/// String fields of a refusal's output record.
pub fn entry_strings(index: u32) -> u8 {
    with_entry(index, |e| e.strings)
}

/// Check-only argument index, including the -1 sentinel.
pub fn entry_check_only(index: u32) -> i8 {
    with_entry(index, |e| e.checkonly)
}

/// Number of entry bytes to compare.
pub fn entry_prefix(index: u32) -> u8 {
    with_entry(index, |e| e.prefix)
}

/// The selected row's original bytes after the running build's prefix mapping.
pub fn entry_bytes(index: u32) -> Address {
    with_entry(index, |e| prefix_c(e))
}

/// Check the selected row's hash through the gate's build-aware pin check.
pub fn entry_pin_ok(index: u32) -> c_int {
    with_entry(index, |e| pin_ok_c(e))
}

/// The table's length (uiguard_count; tests swap it with the table).
pub fn guard_count() -> u32 {
    STATE.count.get()
}

/// Our code's region, NULL before the first install (uiguard_region).
pub fn region() -> Address {
    STATE.region.get()
}

/// The refused call's answer the shared routine returns (C's volatile store to uiguard_ret).
pub fn set_answer(value: u64) {
    STATE.ret.store(value, x4::Ordering::Relaxed);
}

/// The five bytes of our jump into entry `index` (uiguard_patched[index]), as an address.
pub fn patched_bytes(index: u32) -> Address {
    let table = field_pointer::<[[u8; JUMP_BYTES]; MAX], _>(&STATE.patched);
    Address::new(table as usize + JUMP_BYTES * index as usize)
}

/// The frame the shared routine saved, as an address.
fn frame_of(frame: *const u64) -> Address {
    Address::new(frame as usize)
}

/// The claim handler's entry for `index`, or a refusal (uiguard_claim).
fn claim(index: c_uint, handler: Option<ClaimHandler>) -> c_int {
    flag(claims_set::set_claim(index, handler))
}

/// The refusals text in a C buffer of `capacity` bytes (uiguard_refusals_text).
fn refusals_text(out: *mut c_char, capacity: usize) -> c_int {
    status_write::write_refusals(slice_mut(out.cast::<u8>(), capacity))
}

x4::c_api! {
    module "presentation/ui/replay/ui_guard" prefix x4uig;
    state {
        uiguard_installed: c_int = STATE.installed;
        uiguard_restored: c_int = STATE.restored;
        uiguard_live: c_int = STATE.live;
        uiguard_pins_checked: c_int = STATE.pins_checked;
        uiguard_groups: c_uint = STATE.groups;
        uiguard_stage: CText = STATE.stage;
        uiguard_why_text: CText = STATE.why_text;
        uiguard_arm_why: CText = STATE.arm_why;
        uiguard_on: [u8; 320] = STATE.on;
        uiguard_args_kind: [u8; 320] = STATE.args_kind;
        uiguard_claimed: [u8; 320] = STATE.claimed;
        uiguard_claim_by: [Option<extern "C" fn(c_uint, *const u64, *mut u64) -> c_int>; 320] = STATE.claim_by;
        uiguard_claim_why: CText = STATE.claim_why;
        uiguard_lua_string: Option<extern "C" fn(Opaque, c_int, *mut usize) -> *const c_char> = STATE.lua_string;
        uiguard_detail: [c_char; 96] = STATE.detail;
        uiguard_ring_head: c_uint = STATE.ring_head;
        uiguard_ring_tail: c_uint = STATE.ring_tail;
        uiguard_passed: Volatile<i64> = STATE.counts.passed;
        uiguard_queries: Volatile<i64> = STATE.counts.queries;
        uiguard_refused: Volatile<i64> = STATE.counts.refused;
        uiguard_ring_lost: Volatile<i64> = STATE.counts.ring_lost;
        uiguard_allowed: Volatile<i64> = STATE.counts.allowed;
        uiguard_refused_by: [Volatile<i64>; 320] = STATE.counts.refused_by;
        uiguard_wait: c_int = STATE.wait;
        uiguard_wait_groups: c_uint = STATE.wait_groups;
        uiguard_wait_only: [u8; 320] = STATE.wait_only;
        uiguard_wait_calls: [Volatile<i64>; 320] = STATE.wait_calls;
        uiguard_wait_refused: [Volatile<i64>; 320] = STATE.wait_refused;
        uiguard_wait_late: Volatile<i64> = STATE.wait_late;
        uiguard_count: c_uint = STATE.count;
        uiguard_region: Address = STATE.region;
        uiguard_region_size: usize = STATE.region_size;
        uiguard_tramp: [Opaque; 320] = STATE.tramp;
        uiguard_patched: [[u8; 5]; 320] = STATE.patched;
        uiguard_ret: Volatile<u64> = STATE.ret;
    }
    functions {
        fn uiguard_claim(index: c_uint, handler: Option<extern "C" fn(c_uint, *const u64, *mut u64) -> c_int>) -> c_int =
            claim(index, handler);
        fn uiguard_unclaim(handler: Option<extern "C" fn(c_uint, *const u64, *mut u64) -> c_int>) =
            claims_set::clear_claims(handler);
        fn uiguard_pins() -> c_int = flag(pins_verify::verify_pins());
        fn uiguard_arg(frame: *const u64, i: c_uint) -> u64 = args_read::read_arg(frame_of(frame), i);
        fn uiguard_empty_record(index: c_uint, frame: *const u64) -> u64 =
            calls_resolve::write_empty_record(index, frame_of(frame));
        #[hook] fn uiguard_decide(index: u64, frame: *const u64) -> c_int =
            calls_resolve::resolve_call(index, frame_of(frame));
        fn uiguard_install() -> c_int = flag(hooks_install::install_entries());
        fn uiguard_uninstall() = hooks_restore::restore_entries();
        fn uiguard_intact() -> c_int = flag(hooks_verify::verify_intact());
        fn uiguard_installed_count() -> c_uint = hooks_count::count_installed();
        fn uiguard_pass(tick: u64) -> c_int = flag(passes_resolve::resolve_pass(tick));
        fn uiguard_restore() = hooks_restore::restore();
        fn uiguard_arm_using(groups: c_uint) -> c_int = flag(guard_arm::arm_using(groups));
        fn uiguard_arm(groups: c_uint) -> c_int = flag(guard_arm::arm(groups));
        fn uiguard_arm_wait(groups: c_uint) -> c_int = flag(wait_resolve::arm_wait(groups));
        fn uiguard_admit_wait() = wait_resolve::admit_wait();
        fn uiguard_end_wait() -> c_int = flag(wait_resolve::end_wait());
        fn uiguard_wait_status(out: *mut c_char, capacity: usize) -> c_int =
            wait_resolve::write_wait(&mut Row::begin_c(out, capacity));
        fn uiguard_refusals_text(out: *mut c_char, capacity: usize) -> c_int = refusals_text(out, capacity);
        fn uiguard_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_ui_guard_pins = lua_export::ui_guard_pins;
        lua_ui_guard = lua_export::ui_guard;
        lua_ui_guard_wait = lua_export::ui_guard_wait;
        lua_ui_guard_wait_status = lua_export::ui_guard_wait_status;
        lua_ui_guard_status = lua_export::ui_guard_status;
        lua_ui_guard_refusals = lua_export::ui_guard_refusals;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn set_guard_armed() = "(void)(uiguard_armed = 1)";
        fn replay_armed() -> c_int = "uirep_armed";
        fn families() -> c_uint = "uirep_families";
        fn replay_stopped() -> c_int = "uirep_stopped";
        fn replaying() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn probe_frame() -> c_long = "InterlockedCompareExchange(&rid_probe_frame, 0, 0)";
        fn local_phase() -> c_int = "uirep_local_phase()";
        fn wait_asks(caller: u64) -> c_int = "uiguard_wait_asks(caller)";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn ui_thread() -> c_uint = "(unsigned)ui_thread";
        fn pin_failed() -> c_uint = "pin_failed_rva";
        fn set_pin_failed(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn image_base() -> Address = "pnat_base";
        fn selected_table(generated: *const Entry) -> *const Entry =
            "uiguard_tab == uiguard_table ? generated : uiguard_tab";
        fn prefix_c(e: *const Entry) -> Address = "(unsigned char *)UIGUARD_BYTES(e)";
        fn pin_ok_c(e: *const Entry) -> c_int = "hash_ok(X4P(e->rva), e->pin, e->sha)";
        fn swap(rva: c_uint, expected: Address, value: Address) -> c_int = "pview_cas(rva, expected, value, 5)";
        fn region_write(fill: u8) -> c_int = "uiguard_region_write(fill)";
        fn stride(index: c_uint) -> Address = "uiguard_stride(index)";
        fn empty_text() -> Address = "(unsigned char *)uiguard_empty";
        fn lua_tolstring() -> Option<extern "C" fn(Opaque, c_int, *mut usize) -> *const c_char> = "(const char *(*)(void *, int, size_t *))p_lua_tolstring";
    }
    constants {
        UIGUARD_FFI = KIND_FFI;
        UIGUARD_LUA = KIND_LUA;
        UIGUARD_GROUPS = GROUPS;
        UIGUARD_ALL_GROUPS = ALL_GROUPS;
        UIGUARD_RET_ZERO = RET_ZERO;
        UIGUARD_RET_STRING = RET_STRING;
        UIGUARD_RET_STRUCT = RET_STRUCT;
        UIGUARD_MAX = MAX;
        UIGUARD_RING = RING;
        UIGUARD_ARGS_NONE = ARGS_NONE;
        UIGUARD_ARGS_UI_EVENT = ARGS_UI_EVENT;
        UIGUARD_ARGS_SIGNAL = ARGS_SIGNAL;
        UIGUARD_ARG_TEXT = ARG_TEXT;
        UIGUARD_ARGS_TEXT = ARGS_TEXT;
        UIGUARD_ENTRIES = ENTRIES;
        UIGUARD_STUB = STUB;
        UIGUARD_WAIT_OFF = WAIT_OFF;
        UIGUARD_WAIT_ARMED = WAIT_ARMED;
        UIGUARD_WAIT_ON = WAIT_ON;
        UIGUARD_WAIT_OVER = WAIT_OVER;
    }
    layouts {
        type uiguard_entry = Entry {
            name: name, rva: rva, kind: kind, group: group, covered: covered, ret: ret, size: size,
            strings: strings, checkonly: checkonly, prefix: prefix, tail: tail, bytes: bytes, rip: rip,
            jcc_at: jcc_at, jcc_len: jcc_len, jcc_target: jcc_target, pin: pin, sha: sha,
        };
    }
    c_includes {
        "presentation/ui/replay/ui_guard/c_kept.h";
    }
}
