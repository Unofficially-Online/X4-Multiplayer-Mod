//! What the C unit sees of UI lazy while C code still reads it (tools/dev/rust_shell.py), and what it asks of C:
//! the kept C parts (the stack walk, the rows' ring, the detours, our page's code, the Lua runtime's range:
//! ui_lazy/c_kept_*.h, detours.h), the C data (ui_lazy/c_shared*.h), the gate's frame state, the world
//! identities, the UI replay, the status rows.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::state::CText;
use x4::{Address, Row};

use super::sites_find;
use super::state::STATE;
use super::types::{
    CALLERS, CHAIN, Caller, MODE_BLOCK, MODE_KEY, MODE_OBSERVE, MODE_OFF, Observation, RING, TARGET_BUILD,
    TARGET_CARGO, TARGET_CARGO_AFTER, TARGET_MAP, TARGET_MONEY, TARGET_NEED, TARGET_NOTE, TARGET_ORDERS,
    TARGET_RESERVED, TARGET_RESERVED_ALL, TARGET_TRADE, TARGETS,
};
use super::{
    hooks_restore, hooks_verify, lua_export, queries_resolve, status_write, updates_arm, window_set,
};

/// C's UL_TARGETS by its C name (an array length).
const UL_TARGETS: usize = TARGETS;
/// C's UL_CALLERS by its C name (an array length).
const UL_CALLERS: usize = CALLERS;

/// Tests may substitute the walk and report a display frame anywhere below the Lua runtime.
pub type FromLuaFn = extern "C" fn(*mut u32, *mut c_int) -> c_int;
/// The TLS word's source tests put in place of actor_all_tls_rng (C's `uint64_t *(*)(void)`).
pub type TlsWordFn = extern "C" fn() -> *mut u64;

/// A container argument as C passes it on.
fn container_c(container: Address) -> *const c_void {
    container.value() as *const c_void
}

/// Whether the walk reached Lua and whether any earlier frame requested a presentation update.
pub fn from_lua(chain: &mut [u32; CHAIN]) -> (bool, bool) {
    let mut display = 0;
    let lua = from_lua_c(chain.as_mut_ptr(), &mut display);
    (lua != 0, display != 0)
}

/// One UI_LAZY_ROW into the ring (the kept C ul_record).
#[allow(clippy::too_many_arguments)]
pub fn record(
    target: u32,
    container: Address,
    chain: &[u32; CHAIN],
    blocked: bool,
    lua: bool,
    a1: u64,
    a2: u64,
    state: u64,
) {
    record_c(target, container_c(container), chain.as_ptr(), flag(blocked), flag(lua), a1, a2, state);
}

/// The container's state that decides the call's work, for the rows (the kept C ul_state_of).
pub fn state_of(target: u32, container: Address) -> u64 {
    state_of_c(target, container_c(container))
}

/// 1 while target `i`'s trampoline and stub are the ones we wrote (the kept C ul_code_ok).
pub fn code_ok(i: u32) -> bool {
    code_ok_c(i) != 0
}

/// Where lua51_64.dll lies (the kept C ul_lua_module writes ul_lua_base / ul_lua_end); false when absent.
pub fn find_lua_module() -> bool {
    lua_module_c() != 0
}

/// 1 once the rows' ring is allocated.
pub fn ring_present() -> bool {
    ring_present_c() != 0
}

/// The jump X4's first bytes become (C's patch[0]: jmp rel32).
pub const JMP_REL32: u8 = 0xe9;
/// The bytes a target's jump takes (C's 5).
pub const JUMP_BYTES: usize = 5;

/// Writes target `i`'s trampoline and entry stub on our page (kept C ul_write_code over X4's first bytes).
pub fn write_target_code(i: u32) {
    write_target_code_c(i);
}

/// Target `i`'s first bytes as they are now, by a plain copy (C's memcpy from X4P(rva)).
pub fn target_bytes(i: u32) -> [u8; JUMP_BYTES] {
    let mut out = [0u8; JUMP_BYTES];
    target_bytes_c(i, out.as_mut_ptr());
    out
}

/// Target `i`'s first bytes by the guarded read (C's read_local, its answer unused as in C).
pub fn read_target_bytes(i: u32) -> [u8; JUMP_BYTES] {
    let mut out = [0u8; JUMP_BYTES];
    read_target_bytes_c(i, out.as_mut_ptr());
    out
}

/// X4's stolen bytes at the head of target `i`'s trampoline on our page.
pub fn stolen_bytes(i: u32) -> [u8; JUMP_BYTES] {
    let mut out = [0u8; JUMP_BYTES];
    stolen_bytes_c(i, out.as_mut_ptr());
    out
}

/// Swaps target `i`'s first bytes from `expected` to `value` (view_cas_bytes); false when they changed.
pub fn swap_target(i: u32, expected: &[u8; JUMP_BYTES], value: &[u8; JUMP_BYTES]) -> bool {
    swap_target_c(i, expected.as_ptr(), value.as_ptr()) != 0
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// Read a slot of the ring that the native producer fills.
pub fn observation(index: u64) -> &'static Observation {
    refer(ring_entry((index % RING as u64) as usize)).expect("UI ring present")
}

/// Render one published observation for the Lua probe.
pub fn row_text(index: u64, out: &mut [u8]) -> c_int {
    status_write::observation(index, || Row::begin(out))
}

/// ul_ui_query's C form: the kept detours ask it for every call.
fn ui_query(target: c_uint, container: *const c_void, a1: u64, a2: u64) -> c_int {
    flag(queries_resolve::resolve_query(target, Address::new(container as usize), a1, a2))
}

x4::c_api! {
    module "presentation/ui/replay/ui_lazy" prefix x4ulz;
    state {
        ul_map_blocked: u64 = STATE.map_blocked;
        ul_map_passed: u64 = STATE.map_passed;
        ul_window_from: u64 = STATE.window_from;
        ul_window_to: u64 = STATE.window_to;
        ul_mode: c_int = STATE.mode;
        ul_installed: c_int = STATE.installed;
        ul_restored: c_int = STATE.restored;
        ul_done: c_uint = STATE.done;
        ul_page: Address = STATE.page;
        ul_failures: Volatile<i64> = STATE.failures;
        ul_other: [Volatile<i64>; UL_TARGETS] = STATE.other;
        ul_lua: [u64; UL_TARGETS] = STATE.lua;
        ul_sim: [u64; UL_TARGETS] = STATE.sim;
        ul_blocked: u64 = STATE.blocked;
        ul_unmapped: u64 = STATE.unmapped;
        ul_keyed: [u64; UL_TARGETS] = STATE.keyed;
        ul_unkeyed: u64 = STATE.unkeyed;
        ul_replayed: u64 = STATE.replayed;
        ul_replayed_depth: u32 = STATE.replayed_depth;
        ul_tls_word_fn: Option<extern "C" fn() -> *mut u64> = STATE.tls_word_fn;
        ul_lua_base: usize = STATE.lua_base;
        ul_lua_end: usize = STATE.lua_end;
        ul_stage: CText = STATE.stage;
        ul_from_lua_fn: Option<extern "C" fn(*mut u32, *mut c_int) -> c_int> = STATE.from_lua_fn;
        ul_callers: [Caller; UL_CALLERS] = STATE.callers;
        ul_callers_full: u64 = STATE.callers_full;
        ul_display_blocked: u64 = STATE.display_blocked;
        ul_early: u64 = STATE.early;
        ul_display_passed: u64 = STATE.display_passed;
        ul_display_target: [u64; UL_TARGETS] = STATE.display_target;
    }
    functions {
        fn ul_row(index: u64, out: *mut c_char, cap: usize) -> c_int =
            status_write::observation(index, || Row::begin_c(out, cap));
        fn ul_window(from: u64, to: u64) -> c_int = flag(window_set::set_window(from, to));
        fn ul_units_cached(container: *const c_void) -> u64 =
            queries_resolve::units_cached(Address::new(container as usize));
        fn ul_display_rva(rva: u32) -> c_int = flag(sites_find::display(rva));
        fn ul_ui_query(target: c_uint, container: *const c_void, a1: u64, a2: u64) -> c_int =
            ui_query(target, container, a1, a2);
        fn ul_callers_text(out: *mut c_char, cap: usize) -> c_int =
            status_write::write_callers(&mut Row::begin_c(out, cap));
        fn ul_restore() = hooks_restore::restore();
        fn ul_arm(mode: c_int) -> c_int = flag(updates_arm::arm(mode));
        fn ul_owned() -> c_int = flag(hooks_verify::is_owned());
        fn ul_check() -> c_int = flag(hooks_verify::verify_owned());
        fn ul_status(out: *mut c_char, cap: usize) -> c_int = status_write::write_status(&mut Row::begin_c(out, cap));
    }
    lua {
        lua_ui_lazy = lua_export::ui_lazy;
        lua_ui_lazy_callers = lua_export::ui_lazy_callers;
        lua_ui_lazy_status = lua_export::ui_lazy_status;
        lua_ui_lazy_row = lua_export::ui_lazy_row;
    }
    imports {
        fn active() -> c_int = "(int)stats.active";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn boot_phase() -> c_int = "(int)boot_phase";
        fn boot_mode() -> c_int = "(int)boot_mode";
        fn ui_thread() -> c_uint = "(unsigned)ui_thread";
        fn main_thread() -> c_uint = "(unsigned)main_thread";
        fn identities_installed() -> c_int = "(int)world_identity_installed";
        fn replaying() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn from_lua_c(chain: *mut u32, display: &mut c_int) -> c_int =
            "(ul_from_lua_fn ? ul_from_lua_fn : ul_stack_from_lua)(chain, display)";
        fn record_c(target: c_uint, container: *const c_void, chain: *const u32, blocked: c_int, lua: c_int, a1: u64,
                    a2: u64, state: u64) = "ul_record(target, container, chain, blocked, lua, a1, a2, state)";
        fn state_of_c(target: c_uint, container: *const c_void) -> u64 = "ul_state_of(target, container)";
        fn target_state(i: c_uint) -> c_int = "ul_state(i)";
        fn code_ok_c(i: c_uint) -> c_int = "ul_code_ok(i)";
        fn lua_module_c() -> c_int = "ul_lua_module()";
        fn alloc_ring() = "ul_ring_alloc()";
        fn ring_present_c() -> c_int = "ul_ring != NULL";
        fn alloc_page() -> Address = "ul_alloc_page()";
        fn write_target_code_c(i: c_uint) = "ul_write_code(ul_page + UL_STUB * i, i, X4P(ul_targets[i].rva))";
        fn rel(i: c_uint) -> i32 = "ul_rel(i)";
        fn target_bytes_c(i: c_uint, out: *mut u8) = "(void)memcpy(out, X4P(ul_targets[i].rva), 5)";
        fn read_target_bytes_c(i: c_uint, out: *mut u8) = "(void)read_local(X4P(ul_targets[i].rva), out, 5)";
        fn stolen_bytes_c(i: c_uint, out: *mut u8) = "(void)memcpy(out, ul_page + UL_STUB * i, 5)";
        fn swap_target_c(i: c_uint, expected: *const u8, value: *const u8) -> c_int =
            "view_cas_bytes(ul_targets[i].rva, expected, value, 5)";
        fn clear_rows() = "(void)(ul_rows = 0)";
        fn rows() -> i64 = "(int64_t)ul_rows";
        fn clear_needs() = "ul_need_clear()";
        fn clear_money() = "ul_money_clear()";
        fn money_looks() -> u64 = "ul_moneys.looks";
        fn money_us() -> u64 = "ul_money_us()";
        fn clear_reserved() = "ul_reserved_clear()";
        fn reserved_looks() -> u64 = "ul_reserves.looks";
        fn reserved_left() -> u64 = "ul_reserves.left";
        fn need_copies() -> u64 = "ul_needs.copies";
        fn need_copy_us() -> u64 = "ul_need_us()";
        fn need_none() -> u64 = "ul_needs.none";
        fn clear_notes() = "ul_note_clear()";
        fn note_last(what: c_uint) -> u64 = "ul_note_last(what)";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
        fn published_rows() -> i64 = "InterlockedCompareExchange64(&ul_rows, 0, 0)";
        fn ring_entry(slot: usize) -> *const Observation = "&ul_ring[slot]";
        fn target_text(index: usize) -> CText = "ul_targets[index].name";
    }
    constants {
        UL_TARGETS = UL_TARGETS;
        UL_CHAIN = CHAIN;
        UL_RING = RING;
        UL_CALLERS = UL_CALLERS;
        UL_OFF = MODE_OFF;
        UL_OBSERVE = MODE_OBSERVE;
        UL_BLOCK = MODE_BLOCK;
        UL_KEY = MODE_KEY;
        UL_CARGO = TARGET_CARGO;
        UL_TRADE = TARGET_TRADE;
        UL_BUILD = TARGET_BUILD;
        UL_NOTE = TARGET_NOTE;
        UL_NEED = TARGET_NEED;
        UL_MONEY = TARGET_MONEY;
        UL_ORDERS = TARGET_ORDERS;
        UL_MAP = TARGET_MAP;
        UL_RESERVED = TARGET_RESERVED;
        UL_RESERVED_ALL = TARGET_RESERVED_ALL;
        UL_CARGO_AFTER = TARGET_CARGO_AFTER;
    }
    layouts {
        type ul_row_t = Observation {
            ready: ready, tick: tick, key: key, a1: a1, a2: a2, state: state, chain: chain,
            target: target, klass: klass, blocked: blocked, lua: lua, other: other
        };
        type ul_caller_t = Caller { c0: c0, c1: c1, count: count, target: target, used: used };
    }
    c_includes {
        "presentation/ui/replay/ui_lazy/c_shared_ring.h";
        "presentation/ui/replay/ui_lazy/c_kept_query.h";
        "presentation/ui/replay/ui_lazy/c_shared_sites.h";
        "presentation/ui/replay/ui_lazy/detours.h";
        "presentation/ui/replay/ui_lazy/c_kept_code.h";
        "presentation/ui/replay/ui_lazy/c_kept_module.h";
    }
}
