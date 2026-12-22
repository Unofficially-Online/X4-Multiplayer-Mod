//! What the C unit sees of UI exports while C code still reads it (tools/dev/rust_shell.py), and what it asks of
//! C: our page's code, its unwind entry and the page near the image (kept C: ui_exports/c_kept.h), the export
//! directory and a table entry's write (C in both builds, the userdata view uses them: ui_exports/c_shared.h),
//! the gate's frame state and threads, world_identity_key, the status rows.
use core::ffi::{c_char, c_int, c_uint};

use x4::c::*;
use crate::win_ffi::c_long;
use x4::state::CText;
use x4::{Address, Row};

use super::state::STATE;
use super::types::{
    KINDS, MAX, MODE_BLOCK, MODE_OBSERVE, MODE_OFF, PAGE_BYTES, QUEUE, RECORD, RING, ROWS_PER_EXPORT,
    ROWS_PER_TICK, STRING, STUB, STUBS_AT,
};
use super::{
    calls_resolve, captures_encode, captures_read, entries_restore, entries_verify, exports_arm, lua_export,
    marks_set, names_filter, status_write,
};

/// C's UX_MAX by its C name (an array length).
const UX_MAX: usize = MAX;

/// The portable key of a runtime ID tests put in place of world_identity_key (C's `uint64_t (*)(uint64_t)`).
pub type PortableFn = extern "C" fn(u64) -> u64;

/// The image's export directory as ux_directory finds it.
pub struct Directory {
    /// AddressOfFunctions: the RVAs, 4 bytes each.
    pub functions: Address,
    /// AddressOfNames: the name RVAs, 4 bytes each.
    pub names: Address,
    /// AddressOfNameOrdinals: 2 bytes each.
    pub ordinals: Address,
    /// NumberOfNames.
    pub count: u32,
    /// NumberOfFunctions.
    pub functions_count: u32,
}

/// The export directory of the image at `base` of `size` bytes (C's bounds checks); None if malformed.
pub fn directory(base: Address, size: usize) -> Option<Directory> {
    let (mut functions, mut names, mut ordinals) = (0u64, 0u64, 0u64);
    let (mut count, mut functions_count) = (0u32, 0u32);
    let found =
        directory_c(base, size, &mut functions, &mut names, &mut ordinals, &mut count, &mut functions_count);
    (found != 0).then(|| Directory {
        functions: Address::new(functions as usize),
        names: Address::new(names as usize),
        ordinals: Address::new(ordinals as usize),
        count,
        functions_count,
    })
}

/// 1 if `rva` lies in an executable section of the image at `base` (data exports are never redirected).
pub fn code_rva(base: Address, rva: u32) -> c_int {
    code_rva_c(base, rva)
}

/// Hooked export `i`'s table entry: AddressOfFunctions[slot].
pub fn entry_of(i: u32) -> Address {
    STATE.functions.get().offset(4 * STATE.slot.at(i as usize) as usize)
}

/// Hooked export `i`'s stub as an RVA of the image at `base` (C's `(uint32_t)(ux_page + 0x1000u + i * UX_STUB -
/// base)`, wrapping as C's pointer difference does).
pub fn stub_rva(i: u32, base: Address) -> u32 {
    let stub = STATE.page.get().value().wrapping_add(STUBS_AT).wrapping_add(i as usize * STUB);
    stub.wrapping_sub(base.value()) as u32
}

/// An argument word read as a pointer (a relayed text).
pub fn address_of(value: u64) -> Address {
    Address::new(value as usize)
}

/// A pointer as the double Lua gets (C's `(double)(uintptr_t)p`).
pub fn address_number(at: Opaque) -> f64 {
    at.value() as f64
}

/// An address as C's `void *` the common handler jumps through (ux_target's entries).
pub fn opaque_at(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// The NUL-terminated text at `at` as C's `const char *`.
pub fn text_at(at: Address) -> CText {
    CText::from_c(at.value() as *const c_char)
}

/// Writes one table entry (ux_set_entry: the entry made writable, an interlocked exchange, protected back): 1 done.
pub fn set_entry(entry: Address, value: u32) -> c_int {
    set_entry_c(entry, value)
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// The frame the common handler saved, as an address.
fn frame_of(frame: *const u8) -> Address {
    Address::new(frame as usize)
}

/// A C text and its length as bytes.
fn name_bytes<'a>(name: *const c_char, length: usize) -> &'a [u8] {
    refer_slice(name.cast::<u8>(), length)
}

/// ux_mark_relay's C form: a kind string longer than UX_KINDS refuses before its bytes are looked at.
fn mark_relay(name: *const c_char, length: usize, kinds: *const c_char, count: usize) -> c_int {
    if count > KINDS {
        return 0;
    }
    flag(marks_set::set_relay(name_bytes(name, length), name_bytes(kinds, count)))
}

/// ux_encode's C form over the caller's UX_RECORD bytes.
fn encode(index: u32, frame: *const u8, out: *mut u8) -> c_uint {
    captures_encode::encode(index, frame_of(frame), slice_mut(out, RECORD))
}

x4::c_api! {
    module "presentation/ui/replay/ui_exports" prefix x4uxp;
    state {
        ux_installed: c_int = STATE.installed;
        ux_restored: c_int = STATE.restored;
        ux_mode: c_int = STATE.mode;
        ux_blocked: Volatile<i64> = STATE.blocked;
        ux_captured: Volatile<i64> = STATE.captured;
        ux_unportable: Volatile<i64> = STATE.unportable;
        ux_too_long: Volatile<i64> = STATE.too_long;
        ux_queue_full: Volatile<i64> = STATE.queue_full;
        ux_kinds: [[c_char; 13]; UX_MAX] = STATE.kinds;
        ux_portable_fn: Option<extern "C" fn(u64) -> u64> = STATE.portable_fn;
        ux_stage: CText = STATE.stage;
        ux_count: c_uint = STATE.count;
        ux_name: [CText; UX_MAX] = STATE.name;
        ux_target: [Opaque; UX_MAX] = STATE.target;
        ux_calls: [Volatile<i64>; UX_MAX] = STATE.calls;
        ux_boot_calls: Volatile<i64> = STATE.boot_calls;
        ux_relayed: Volatile<i64> = STATE.relayed;
        ux_rows: Volatile<i64> = STATE.rows;
        ux_dropped: Volatile<i64> = STATE.dropped;
        ux_tick_rows: Volatile<i64> = STATE.tick_rows;
        ux_relay_depth: Volatile<c_long> = STATE.relay_depth;
        ux_page: Address = STATE.page;
    }
    functions {
        fn ux_is_query(name: *const c_char) -> c_int = flag(names_filter::is_query(Address::new(name as usize)));
        fn ux_encode(index: u32, frame: *const u8, out: *mut u8) -> c_uint = encode(index, frame, out);
        fn ux_take(out: *mut c_char, cap: usize) -> c_int = captures_read::read_capture(slice_mut(out.cast::<u8>(), cap));
        #[hook] fn ux_record(index: u32, frame: *const u8) -> u32 = calls_resolve::resolve_call(index, frame_of(frame));
        fn ux_restore() = entries_restore::restore();
        fn ux_mark_block(name: *const c_char, length: usize) -> c_int =
            flag(marks_set::set_block(name_bytes(name, length)));
        fn ux_mark_relay(name: *const c_char, length: usize, kinds: *const c_char, count: usize) -> c_int =
            mark_relay(name, length, kinds, count);
        fn ux_arm_using(base: Address, size: usize) -> c_int = flag(exports_arm::arm_using(base, size));
        fn ux_arm(mode: c_int) -> c_int = flag(exports_arm::arm(mode));
        fn ux_check() -> c_int = flag(entries_verify::verify_entries());
        fn ux_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            status_write::write_row(index, &mut Row::begin_c(out, cap));
        fn ux_status(out: *mut c_char, cap: usize) -> c_int = status_write::write_status(&mut Row::begin_c(out, cap));
    }
    lua {
        lua_ui_exports = lua_export::ui_exports;
        lua_ui_exports_relay_kinds = lua_export::ui_exports_relay_kinds;
        lua_ui_exports_take = lua_export::ui_exports_take;
        lua_ui_exports_name = lua_export::ui_exports_name;
        lua_ui_exports_address = lua_export::ui_exports_address;
        lua_ui_exports_block = lua_export::ui_exports_block;
        lua_ui_exports_status = lua_export::ui_exports_status;
        lua_ui_exports_row = lua_export::ui_exports_row;
        lua_ui_exports_relay = lua_export::ui_exports_relay;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn active() -> c_int = "(int)stats.active";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn boot_phase() -> c_int = "(int)boot_phase";
        fn boot_mode() -> c_int = "(int)boot_mode";
        fn ui_thread() -> c_uint = "(unsigned)ui_thread";
        fn main_thread() -> c_uint = "(unsigned)main_thread";
        fn image_base() -> Address = "image";
        fn identity_key(runtime: u64, class: &mut c_uint) -> u64 = "world_identity_key(runtime, class)";
        fn directory_c(base: Address, size: usize, functions: &mut u64, names: &mut u64, ordinals: &mut u64,
                       count: &mut u32, nfunctions: &mut u32) -> c_int =
            "ux_directory(base, size, (uint32_t **)functions, (uint32_t **)names, (uint16_t **)ordinals, count, nfunctions)";
        fn code_rva_c(base: Address, rva: u32) -> c_int = "ux_code_rva(base, rva)";
        fn set_entry_c(entry: Address, value: u32) -> c_int = "ux_set_entry((uint32_t *)entry, value)";
        fn alloc_page(base: Address, size: usize) -> Address = "ux_alloc_page(base, size)";
        fn write_code(page: Address, count: c_uint) = "ux_write_code(page, count)";
        fn unwind(page: Address) -> c_int = "ux_unwind(page)";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        UX_MAX = UX_MAX;
        UX_STUB = STUB;
        UX_RING = RING;
        UX_ROWS_PER_EXPORT = ROWS_PER_EXPORT;
        UX_ROWS_PER_TICK = ROWS_PER_TICK;
        UX_PAGE_BYTES = PAGE_BYTES;
        UX_KINDS = KINDS;
        UX_STRING = STRING;
        UX_RECORD = RECORD;
        UX_QUEUE = QUEUE;
        UX_OFF = MODE_OFF;
        UX_OBSERVE = MODE_OBSERVE;
        UX_BLOCK = MODE_BLOCK;
    }
    c_includes {
        "presentation/ui/replay/ui_exports/c_kept.h";
    }
}
