//! What the C unit sees of Find order while C code still reads it (tools/dev/rust_shell.py), the calls into the C
//! neighbours and into the kept C parts (c_kept.h: the two thunk hooks, which call the bodies here; c_kept_swap.h:
//! the rel32 swap).
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::{Reader, Volatile, cstr_bounded, flag};
use x4::data::{find_component_action, find_space_in_range_action, scripts};
use x4::{Address, Row};

use super::rows_write::{read_cursor, write_row, write_status};
use super::state::STATE;
use super::types::{
    FindRow, IDS, MAX, NAME_BYTES, RING, SCOPES, SPACE_DEPTH, SPACE_MAX, SPACE_THUNK, ScopeEntry, THUNK,
    mode, site, world_key,
};
use super::{lua_export, pins_verify, sites_arm, sites_restore, trees_apply, vectors_apply};

/// C's find_order_lookup_fn: runtime ID -> portable key, its WORLD_KEY_* kind through the pointer.
type LookupFn = extern "C" fn(u64, *mut c_uint) -> u64;

/// The lookup a hook passes (world_identity_key, or a test's): a runtime ID to its portable key and kind.
#[derive(Clone, Copy)]
pub struct Lookup(Option<LookupFn>);

impl Lookup {
    /// The portable key of `runtime` (0 none), its kind into `klass`; C calls it unchecked, so NULL ends the
    /// process.
    pub fn key(self, runtime: u64, klass: &mut u32) -> u64 {
        (self.0.expect("find_order: lookup"))(runtime, klass)
    }
}

/// `count` words at `at` into the work's raw buffer in ONE reader call (C's `reader(head[0], find_order_raw,
/// raw * 8)`); false when the reader fails.
pub fn read_words(reader: Reader, at: Address, count: usize) -> bool {
    let read = reader.0.expect("reader callback");
    STATE.work.raw.with_mut(|raw| {
        read(at.as_c().cast_const().cast(), raw.as_mut_ptr().cast(), count * size_of::<usize>()) != 0
    })
}

/// lockstep_mix (inline SplitMix64 matching core/seed_core.h).
#[inline(always)]
pub fn lockstep_mix(x: u64) -> u64 {
    x4::lockstep::mix(x)
}

const _: extern "C" fn(u64) -> u64 = lockstep_mix_c;

/// The key of the running script frame's owner scope; 0 without a frame or owner (script_rng's thread-local
/// frame).
pub fn script_scope() -> u64 {
    script_scope_c()
}

/// The running script's name: the owner frame's, else the frame's; None without a frame. Read at most 63 bytes
/// (C's strlen and cut to 63; the name is a char[64]).
pub fn script_name<'a>() -> Option<&'a [u8]> {
    cstr_bounded(script_name_c(), NAME_BYTES - 1)
}

/// world_identity's map is installed.
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// A Lua method may act now (gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C swap of the component finds' rel32 (c_kept_swap.h): true when it held `expected` and now `value`.
pub fn swap(expected: i32, value: i32) -> bool {
    swap_c(expected, value) != 0
}

/// The kept C swap of the range finds' rel32 (c_kept_swap.h): true when it held `expected` and now `value`.
pub fn space_swap(expected: i32, value: i32) -> bool {
    space_swap_c(expected, value) != 0
}

/// C's find_order_row: 0 past the written rows (the out buffer untouched), else the row.
fn row_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let cursor = read_cursor();
    if index as i64 >= cursor {
        return 0;
    }
    write_row(&mut Row::begin_c(out, capacity), index, cursor)
}

x4::c_api! {
    module "determinism/scripts/find_order" prefix x4ford;
    state {
        find_order_active: Volatile<c_long> = STATE.install.active;
        find_order_armed: c_int = STATE.install.armed;
        find_order_installed: c_int = STATE.install.installed;
        find_order_restored: c_int = STATE.install.restored;
        find_order_mode: c_int = STATE.install.mode;
        find_order_space_installed: c_int = STATE.install.space_installed;
        find_order_original_rel: i32 = STATE.install.original_rel;
        find_order_patched_rel: i32 = STATE.install.patched_rel;
        find_order_space_original_rel: i32 = STATE.install.space_original_rel;
        find_order_space_patched_rel: i32 = STATE.install.space_patched_rel;
        find_order_scopes: [ScopeEntry; 1024] = STATE.scopes;
        find_order_scopes_tick: u64 = STATE.scopes_tick;
        find_order_ring: [FindRow; 4096] = STATE.ring;
        find_order_calls: Volatile<i64> = STATE.counters.calls;
        find_order_applied: Volatile<i64> = STATE.counters.applied;
        find_order_observed: Volatile<i64> = STATE.counters.observed;
        find_order_passed: Volatile<i64> = STATE.counters.passed;
        find_order_threads: Volatile<i64> = STATE.counters.threads;
        find_order_empty: Volatile<i64> = STATE.counters.empty;
        find_order_candidates: Volatile<i64> = STATE.counters.candidates;
        find_order_duplicates: Volatile<i64> = STATE.counters.duplicates;
        find_order_unmapped: Volatile<i64> = STATE.counters.unmapped;
        find_order_reordered: Volatile<i64> = STATE.counters.reordered;
        find_order_collisions: Volatile<i64> = STATE.counters.collisions;
        find_order_oversize: Volatile<i64> = STATE.counters.oversize;
        find_order_unreadable: Volatile<i64> = STATE.counters.unreadable;
        find_order_foreign: Volatile<i64> = STATE.counters.foreign;
        find_order_cursor: Volatile<i64> = STATE.counters.cursor;
        find_order_failures: Volatile<i64> = STATE.counters.failures;
        find_order_created: Volatile<i64> = STATE.counters.created;
        find_order_space_calls: Volatile<i64> = STATE.counters.space_calls;
        find_order_space_candidates: Volatile<i64> = STATE.counters.space_candidates;
        find_order_space_reordered: Volatile<i64> = STATE.counters.space_reordered;
    }
    functions {
        fn find_order_process(back: usize, vector: *mut c_void,
            reader: Option<extern "C" fn(*const c_void, *mut c_void, usize) -> c_int>,
            lookup: Option<extern "C" fn(u64, *mut c_uint) -> u64>) =
            vectors_apply::apply_vector(back, Address::new(vector as usize), Reader(reader), Lookup(lookup));
        fn find_order_space_process(back: usize, tree: *mut c_void,
            reader: Option<extern "C" fn(*const c_void, *mut c_void, usize) -> c_int>,
            lookup: Option<extern "C" fn(u64, *mut c_uint) -> u64>) =
            trees_apply::apply_tree(back, Address::new(tree as usize), Reader(reader), Lookup(lookup));
        fn find_order_space_next(node: usize, reader: Option<extern "C" fn(*const c_void, *mut c_void, usize) -> c_int>) -> usize =
            trees_apply::find_next(node, Reader(reader));
        fn find_order_pinned() -> c_int = flag(pins_verify::verify_component());
        fn find_order_space_pinned() -> c_int = flag(pins_verify::verify_space());
        fn find_order_prepare() -> c_int = flag(sites_arm::prepare_component());
        fn find_order_space_prepare() -> c_int = flag(sites_arm::prepare_space());
        fn find_order_owned() -> c_int = flag(sites_arm::owned());
        fn find_order_arm(mode: c_int) -> c_int = flag(sites_arm::arm(mode));
        fn find_order_restore() = sites_restore::restore();
        fn find_order_status(out: *mut c_char, capacity: usize) -> c_int =
            write_status(&mut Row::begin_c(out, capacity));
        fn find_order_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_c(index, out, capacity);
    }
    lua {
        lua_find_order = lua_export::find_order;
        lua_find_order_status = lua_export::find_order_status;
        lua_find_order_row = lua_export::find_order_row;
    }
    imports {
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn script_scope_c() -> u64 =
            "(script_rng_current && script_rng_current->owner ? script_rng_current->owner->key : 0)";
        fn script_name_c() -> *const c_char = "(script_rng_current ? (script_rng_current->owner ? script_rng_current->owner->id.name : script_rng_current->id.name) : NULL)";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn swap_c(expected: i32, value: i32) -> c_int = "find_order_swap(expected, value)";
        fn space_swap_c(expected: i32, value: i32) -> c_int = "find_order_space_swap(expected, value)";
    }
    constants {
        FIND_ORDER_EXECUTE = find_component_action::function::EXECUTE.rva;
        FIND_ORDER_SITE = find_component_action::site::STORE_CALL.rva;
        FIND_ORDER_ASSIGN = scripts::proposed::function::FIND_STORE_RESULT.rva;
        FIND_ORDER_SPACE_EXECUTE = find_space_in_range_action::function::EXECUTE.rva;
        FIND_ORDER_SPACE_SITE = find_space_in_range_action::site::STORE_CALL.rva;
        FIND_ORDER_SPACE_ASSIGN = find_space_in_range_action::function::STORE_RESULT.rva;
        FIND_ORDER_SPACE_STORE = find_space_in_range_action::proposed::function::STORE_TREE_COMPONENTS.rva;
        FIND_ORDER_THUNK = THUNK;
        FIND_ORDER_SPACE_THUNK = SPACE_THUNK;
        FIND_ORDER_MAX = MAX;
        FIND_ORDER_SPACE_MAX = SPACE_MAX;
        FIND_ORDER_SPACE_DEPTH = SPACE_DEPTH;
        FIND_ORDER_SCOPES = SCOPES;
        FIND_ORDER_RING = RING;
        FIND_ORDER_IDS = IDS;
        FIND_ORDER_OFF = mode::OFF;
        FIND_ORDER_OBSERVE = mode::OBSERVE;
        FIND_ORDER_SORT = mode::SORT;
        FIND_ORDER_SITE_COMPONENT = site::COMPONENT;
        FIND_ORDER_SITE_SPACE = site::SPACE;
        WORLD_KEY_SAVED = world_key::SAVED;
        WORLD_KEY_CREATED = world_key::CREATED;
        WORLD_KEY_NONE = world_key::NONE;
    }
    layouts {
        type find_order_scope_t = ScopeEntry { tick: tick, scope: scope, count: count, used: used };
        type find_order_row_t = FindRow {
            tick: tick, scope: scope, ordinal: ordinal, set: set, native: native, ids: ids, raw: raw,
            duplicates: duplicates, unmapped: unmapped, count: count, moved: moved, shown: shown, mode: mode,
            site: site, name: name
        };
    }
    c_includes {
        "determinism/scripts/find_order/c_kept.h";
        "determinism/scripts/find_order/c_kept_swap.h";
    }
}
