//! What the C unit sees of Loadout order while C code still reads it (tools/dev/rust_shell.py): the six entries X4
//! calls through the kept C part's stubs (c_kept.h), the rest loop its detours call, the calls into X4's functions
//! and into the C neighbours, and the thread-local the tests set (c_shared.h).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag};
use x4::{Address, CText, Row};

use super::rows_write::{write_out_row, write_row, write_status};
use super::state::STATE;
use super::types::{
    Args, CALLS, DETOURS, Mode, NAME, NODES, RING, ROW_NAME, RowCells, SHOWN, STOP_REASON, TARGETS, call,
    row_kind, world_key,
};
use super::{
    calls_apply, lua_export, maps_apply, maps_read, names_read, rests_apply, upgrade_groups, vectors_apply,
    window_set,
};

/// X4's function behind a call site, as the stubs call it: eight arguments passed on (C's ll_fn).
pub type LlFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
) -> u64;
/// A test's stand-in for X4's function (None in the game).
pub type NativeFn = Option<LlFn>;

/// X4's function of call `i` (the test's stand-in when set) on the call's own arguments: its result.
pub fn native_call(i: usize, args: &Args) -> u64 {
    let function = STATE.native.at(i).unwrap_or_else(|| {
        x4::image::address(TARGETS[i].rva).as_c_fn::<LlFn>().expect("loadout_order: X4's function of a call")
    });
    let [a, b, c, d, e, f, g, h] = args.map(|arg| arg.as_c().cast::<c_void>());
    function(a, b, c, d, e, f, g, h)
}

/// The container a generator on this thread works for (C's thread-local ll_current; NULL outside one).
pub fn current() -> Address {
    Address::new(current_c() as usize)
}

/// Note the container a generator on this thread works for (C's `ll_current = container`).
pub fn current_set(container: Address) {
    let _ = current_set_c(container.as_c().cast_const().cast());
}

/// A ware's ID (supply_wants.h; "?" when unreadable) into `out`, zero-ended.
pub fn ware_id(ware: Address, out: &mut [u8; NAME]) {
    let mut text: [c_char; NAME] = [0; NAME];
    let _ = ware_id_c(ware.as_c().cast_const().cast(), &mut text);
    for (byte, &c) in out.iter_mut().zip(text.iter()) {
        *byte = c as u8;
    }
}

/// The portable key of a runtime ID (world_identity.h); writes its kind.
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// Call `i`'s name in rows (the kept C table ll_calls).
pub fn call_name(i: usize) -> CText {
    CText::from_c(call_name_c(i as c_uint))
}

/// Rest loop `j`'s name in rows (the kept C table ll_detours).
pub fn detour_name(j: usize) -> CText {
    CText::from_c(detour_name_c(j as c_uint))
}

/// A Lua method may act now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C arming (c_kept_arm.h): stubs, detours and swaps in place, the mode set; true when armed.
pub fn arm(mode: Mode) -> bool {
    arm_c(mode.0) != 0
}

/// The eight arguments of a call through a stub.
#[allow(clippy::too_many_arguments)]
fn args_of(
    a: *mut c_void,
    b: *mut c_void,
    c: *mut c_void,
    d: *mut c_void,
    e: *mut c_void,
    f: *mut c_void,
    g: *mut c_void,
    h: *mut c_void,
) -> Args {
    [a, b, c, d, e, f, g, h].map(|arg| Address::new(arg as usize))
}

/// C's ll_nodes: the map's nodes into the caller's NODES-entry array; their count, 0xffffffff when they do not fit.
fn nodes_c(map: *mut u8, nodes: *mut *mut u8) -> c_uint {
    let room = x4::c::slice_mut(nodes.cast::<Address>(), NODES);
    maps_read::read_nodes(Address::new(map as usize), room).map_or(u32::MAX, |count| count as u32)
}

/// C's ll_row: 0 without a ring or past the rows (the out buffer untouched), else the row.
fn row_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let count = STATE.rows.load(core::sync::atomic::Ordering::SeqCst);
    let Some(ring) = STATE.ring.get() else {
        return 0;
    };
    if index as i64 >= count {
        return 0;
    }
    write_row(&mut Row::begin_c(out, capacity), &ring, index, count)
}

/// Writes `GenerateLoadout`'s 5 original entry bytes into `out`.
fn gl_orig_c(out: *mut u8) {
    let mut orig = [0u8; 5];
    upgrade_groups::orig_bytes(&mut orig);
    x4::c::slice_mut(out, 5).copy_from_slice(&orig);
}

/// Writes the 96-byte `GenerateLoadout` entry stub into `out` targeting `entry` and returning to `back`.
fn gl_write_stub_c(out: *mut u8, entry: *const c_void, back: *const c_void) {
    let mut stub = [0u8; upgrade_groups::STUB_BYTES];
    upgrade_groups::write_stub(&mut stub, Address::new(entry as usize), Address::new(back as usize));
    x4::c::slice_mut(out, upgrade_groups::STUB_BYTES).copy_from_slice(&stub);
}

x4::c_api! {
    module "determinism/scripts/loadout_order" prefix x4ll;
    state {
        ll_mode: c_int = STATE.mode;
        ll_installed: c_int = STATE.installed;
        ll_restored: c_int = STATE.restored;
        ll_done: c_uint = STATE.done;
        ll_ring: *mut RowCells = STATE.ring;
        ll_rows: Volatile<i64> = STATE.rows;
        ll_failures: Volatile<i64> = STATE.failures;
        ll_from: u64 = STATE.window_from;
        ll_to: u64 = STATE.window_to;
        ll_count: [u64; 6] = STATE.calls;
        ll_rests: u64 = STATE.rests;
        ll_moved: u64 = STATE.moved;
        ll_relinked: u64 = STATE.relinked;
        ll_stage: *const c_char = STATE.stage;
        ll_native: [Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, *mut c_void,
            *mut c_void, *mut c_void, *mut c_void) -> u64>; 6] = STATE.native;
    }
    functions {
        fn ll_macro_name(macro_object: *const c_void, out: *mut c_char, cap: usize) -> usize =
            names_read::read_macro_name(Address::new(macro_object as usize), x4::c::slice_mut(out.cast::<u8>(), cap));
        fn ll_next(node: *const u8) -> *mut u8 = maps_read::find_next(Address::new(node as usize)).as_c();
        fn ll_nodes(map: *mut u8, nodes: *mut *mut u8) -> c_uint = nodes_c(map, nodes);
        fn ll_stock(container: *const u8, macro_object: *const c_void) -> i32 =
            maps_read::read_stock(Address::new(container as usize), Address::new(macro_object as usize));
        fn ll_canonical_map(map: *mut u8, second_key: c_int) =
            maps_apply::apply_canonical_map(Address::new(map as usize), second_key != 0);
        fn ll_note_out(site: c_uint, container: *const u8, map: *mut u8) =
            write_out_row(site as usize, Address::new(container as usize), Address::new(map as usize));
        fn ll_rest(map: *mut u8, todo: u32, left: u32, detour: u32) -> u32 =
            rests_apply::apply_rest(Address::new(map as usize), todo, left, detour);
        fn ll_canonical_wares(vec: *mut u8) = vectors_apply::apply_canonical_wares(Address::new(vec as usize));
        fn ll_sort_candidates(vec: *mut u8) -> *const c_char =
            vectors_apply::apply_sorted_candidates(Address::new(vec as usize)).map_or(core::ptr::null(), |why| why.as_ptr());
        fn ll_wares_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_wares(&args_of(a, b, c, d, e, f, g, h));
        fn ll_ammo_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_generator(call::AMMO, &args_of(a, b, c, d, e, f, g, h));
        fn ll_deployable_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_generator(call::DEPLOYABLE, &args_of(a, b, c, d, e, f, g, h));
        fn ll_unit_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_generator(call::UNIT, &args_of(a, b, c, d, e, f, g, h));
        fn ll_existing_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_existing(&args_of(a, b, c, d, e, f, g, h));
        fn ll_pick_entry(a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 =
            calls_apply::apply_pick(&args_of(a, b, c, d, e, f, g, h));
        fn ll_upgrade_groups_entry(vec: *mut u8) =
            upgrade_groups::apply_upgrade_groups(Address::new(vec as usize));
        fn ll_gl_orig(out: *mut u8) = gl_orig_c(out);
        fn ll_gl_pin(at: *const u8, patched: c_int) -> c_int =
            flag(upgrade_groups::pin_ok(Address::new(at as usize), patched != 0));
        fn ll_gl_write_stub(out: *mut u8, entry: *const c_void, back: *const c_void) =
            gl_write_stub_c(out, entry, back);
        fn ll_window(from: u64, to: u64) -> c_int = flag(window_set::set_window(from, to));
        fn ll_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_c(index, out, capacity);
        fn ll_status(out: *mut c_char, capacity: usize) -> c_int = write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_loadout_order = lua_export::loadout_order;
        lua_loadout_order_status = lua_export::loadout_order_status;
        lua_loadout_order_row = lua_export::loadout_order_row;
    }
    imports {
        fn current_c() -> *const c_void = "ll_current";
        fn current_set_c(container: *const c_void) -> *const c_void = "(ll_current = container)";
        fn ware_id_c(ware: *const c_void, out: &mut [c_char; 96]) -> c_int =
            "(sw_ware_id_cap(ware, *out, LL_NAME), 0)";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn call_name_c(i: c_uint) -> *const c_char = "ll_calls[i].name";
        fn detour_name_c(j: c_uint) -> *const c_char = "ll_detours[j].name";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn arm_c(mode: c_int) -> c_int = "ll_arm(mode)";
    }
    constants {
        LL_CALLS = CALLS;
        LL_DETOURS = DETOURS;
        LL_STOP_REASON = STOP_REASON;
        LL_RING = RING;
        LL_SHOWN = SHOWN;
        LL_NODES = NODES;
        LL_NAME = NAME;
        LL_ROW_NAME = ROW_NAME;
        LL_OFF = Mode::OFF.0;
        LL_OBSERVE = Mode::OBSERVE.0;
        LL_CANONICAL = Mode::CANONICAL.0;
        LL_WARES = call::WARES;
        LL_AMMO = call::AMMO;
        LL_DEPLOYABLE = call::DEPLOYABLE;
        LL_UNIT = call::UNIT;
        LL_EXISTING = call::EXISTING;
        LL_PICK = call::PICK;
        LL_KIND_OUT = row_kind::OUT;
        LL_KIND_REMAINDER = row_kind::REMAINDER;
        WORLD_KEY_SAVED = world_key::SAVED;
        WORLD_KEY_CREATED = world_key::CREATED;
        WORLD_KEY_NONE = world_key::NONE;
    }
    layouts {
        type ll_row_t = RowCells {
            ready: ready, tick: tick, key: key, ptr: ptr, amount: amount, stock: stock, count: count, todo: todo,
            rem: rem, name: name, site: site, klass: klass, kind: kind, moved: moved
        };
    }
    c_includes {
        "determinism/scripts/loadout_order/c_kept.h";
        "determinism/scripts/loadout_order/c_kept_arm.h";
    }
}
