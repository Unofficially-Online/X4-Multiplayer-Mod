//! What the C unit sees of Order canon while C code still reads it (tools/dev/rust_shell.py): the pick and the
//! comparator the kept C part's stubs call, the census walk macro_arena.h shares, the rows, and the calls into the
//! kept C arming and loadout_order.h's macro names and candidate sort.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag};
use crate::win_ffi::c_long;
use x4::data::defensible;
use x4::{Address, CText, Row};

use super::census_arm::{arm_map_sample, arm_tick_sample};
use super::census_write::{write_row as write_census_row, write_rows, write_status as write_census_status};
use super::maps_read::read_map;
use super::order_resolve::resolve_less;
use super::picks_apply::apply_pick;
use super::rows_write::{write_row, write_status};
use super::state::STATE;
use super::types::{
    Args, CENSUS_ENTRIES, CENSUS_RING, CensusRowCells, Entry, IDS_PER_ROW, Mode, NAME_BYTES, NODES, RING,
    ROW_NAME_BYTES, RowCells, SHOWN, TYPE_MACRO, TYPE_WARE,
};
use super::{census_arm, lua_export, window_set};

/// X4's candidate pick as the stub calls it: eight arguments passed on (C's oc_fn).
pub type OcFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
) -> u64;
/// A test's stand-in for X4's pick (None in the game).
pub type NativeFn = Option<OcFn>;

/// X4's pick (the test's stand-in when set) on the call's own arguments: its result.
pub fn native_pick(args: &Args) -> u64 {
    let function = STATE.native.get().unwrap_or_else(|| {
        x4::image::address(defensible::function::PICK_EQUIPMENT_CANDIDATE.rva)
            .as_c_fn::<OcFn>()
            .expect("order_canon: X4's candidate pick")
    });
    let [a, b, c, d, e, f, g, h] = args.map(|arg| arg.as_c().cast::<c_void>());
    function(a, b, c, d, e, f, g, h)
}

/// loadout_order.h's ll_sort_candidates on X4's candidate list: None, or why the order could not be set.
pub fn sort_candidates(vector: Address) -> Option<CText> {
    let why = CText::from_c(sort_candidates_c(vector.as_c()));
    if why.is_null() { None } else { Some(why) }
}

/// loadout_order.h's ll_macro_name into a NAME_BYTES buffer (zero-ended; "" when unreadable).
pub fn macro_name(macro_object: Address, out: &mut [u8; NAME_BYTES]) {
    let mut text: [c_char; NAME_BYTES] = [0; NAME_BYTES];
    let _ = macro_name_c(macro_object.as_c().cast_const().cast(), &mut text);
    for (byte, &c) in out.iter_mut().zip(text.iter()) {
        *byte = c as u8;
    }
}

/// loadout_order.h's ll_macro_name into a row's ROW_NAME_BYTES buffer (zero-ended; "" when unreadable).
pub fn row_name(macro_object: Address, out: &mut [u8; ROW_NAME_BYTES]) {
    let mut text: [c_char; ROW_NAME_BYTES] = [0; ROW_NAME_BYTES];
    let _ = row_name_c(macro_object.as_c().cast_const().cast(), &mut text);
    for (byte, &c) in out.iter_mut().zip(text.iter()) {
        *byte = c as u8;
    }
}

/// A Lua method may act now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C arming (c_kept_arm.h): stubs and detour in place, the mode set; true when armed.
pub fn arm(mode: Mode) -> bool {
    arm_c(mode.0) != 0
}

/// C's oc_pick: the eight arguments of the pick, its site.
#[allow(clippy::too_many_arguments)]
fn pick_c(
    site: u32,
    a: *mut c_void,
    b: *mut c_void,
    c: *mut c_void,
    d: *mut c_void,
    e: *mut c_void,
    f: *mut c_void,
    g: *mut c_void,
    h: *mut c_void,
) -> u64 {
    let args: Args = [a, b, c, d, e, f, g, h].map(|arg| Address::new(arg as usize));
    apply_pick(site, &args)
}

/// C's oc_row: 0 without a ring or past the rows (the out buffer untouched), else the row.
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

/// C's ao_walk: the map's entries into the caller's `room` entries; their count, `*partial` 1 when it broke off.
fn walk_c(map: *const u8, entries: *mut Entry, room: usize, partial: *mut c_int) -> usize {
    let (count, broke_off) = read_map(Address::new(map as usize), x4::c::slice_mut(entries, room));
    x4::c::put(partial, c_int::from(broke_off));
    count
}

/// C's ao_row: 0 without a ring, past the rows or past the ring (the out buffer untouched), else the row.
fn census_row_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let count = STATE.census_rows.load(core::sync::atomic::Ordering::SeqCst);
    let Some(ring) = STATE.census_ring.get() else {
        return 0;
    };
    if index as i64 >= count || index >= CENSUS_RING as u64 {
        return 0;
    }
    write_census_row(&mut Row::begin_c(out, capacity), &ring.rows()[index as usize], index)
}

x4::c_api! {
    module "determinism/scripts/order_canon" prefix x4oc;
    state {
        oc_mode: c_int = STATE.mode;
        oc_installed: c_int = STATE.installed;
        oc_restored: c_int = STATE.restored;
        oc_done: c_uint = STATE.done;
        oc_orgsub_done: c_uint = STATE.orgsub_done;
        oc_ring: *mut RowCells = STATE.ring;
        oc_rows: Volatile<i64> = STATE.rows;
        oc_failures: Volatile<i64> = STATE.failures;
        oc_orgsub_calls: Volatile<i64> = STATE.orgsub_calls;
        oc_from: u64 = STATE.window_from;
        oc_to: u64 = STATE.window_to;
        oc_picks_seen: u64 = STATE.picks_seen;
        oc_moved: u64 = STATE.moved;
        oc_less_ware: u64 = STATE.less_ware;
        oc_less_macro: u64 = STATE.less_macro;
        oc_inverted_ware: u64 = STATE.inverted_ware;
        oc_inverted_macro: u64 = STATE.inverted_macro;
        oc_stage: *const c_char = STATE.stage;
        oc_native: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, *mut c_void,
            *mut c_void, *mut c_void, *mut c_void) -> u64> = STATE.native;
        ao_ring: *mut CensusRowCells = STATE.census_ring;
        ao_rows: Volatile<i64> = STATE.census_rows;
        ao_tick: u64 = STATE.census_tick;
        ao_totals: [[u64; 2]; 2] = STATE.census_totals;
        ao_armed: c_int = STATE.census_armed;
        ao_sampled: Volatile<c_long> = STATE.census_sampled;
        ao_stage: *const c_char = STATE.census_stage;
    }
    functions {
        fn oc_less(a: *const u8, b: *const u8) -> u64 =
            resolve_less(Address::new(a as usize), Address::new(b as usize));
        fn oc_pick(site: u32, a: *mut c_void, b: *mut c_void, c: *mut c_void, d: *mut c_void, e: *mut c_void,
            f: *mut c_void, g: *mut c_void, h: *mut c_void) -> u64 = pick_c(site, a, b, c, d, e, f, g, h);
        fn oc_window(from: u64, to: u64) -> c_int = flag(window_set::set_window(from, to));
        fn oc_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_c(index, out, capacity);
        fn oc_status(out: *mut c_char, capacity: usize) -> c_int = write_status(&mut Row::begin_c(out, capacity));
        fn ao_walk(map: *const u8, entries: *mut Entry, room: usize, partial: *mut c_int) -> usize =
            walk_c(map, entries, room, partial);
        fn ao_emit(when: c_uint, kind: c_uint, entries: *const Entry, total: usize, partial: c_int) =
            write_rows(when, kind, x4::c::refer_slice(entries, total), partial);
        fn ao_sample_map(when: c_uint, kind: c_uint, map: *const u8) =
            arm_map_sample(when, kind, Address::new(map as usize));
        fn ao_arm(tick: u64) -> c_int = flag(census_arm::arm(tick));
        fn ao_on_tick() = arm_tick_sample();
        fn ao_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = census_row_c(index, out, capacity);
        fn ao_status(out: *mut c_char, capacity: usize) -> c_int =
            write_census_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_order_canon = lua_export::order_canon;
        lua_order_canon_status = lua_export::order_canon_status;
        lua_order_canon_row = lua_export::order_canon_row;
        lua_address_order = lua_export::address_order;
        lua_address_order_status = lua_export::address_order_status;
        lua_address_order_row = lua_export::address_order_row;
    }
    imports {
        fn sort_candidates_c(vector: *mut u8) -> *const c_char = "ll_sort_candidates(vector)";
        fn macro_name_c(object: *const c_void, out: &mut [c_char; 96]) -> usize =
            "ll_macro_name(object, *out, LL_NAME)";
        fn row_name_c(object: *const c_void, out: &mut [c_char; 40]) -> usize =
            "ll_macro_name(object, *out, LL_ROW_NAME)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn arm_c(mode: c_int) -> c_int = "oc_arm(mode)";
    }
    constants {
        OC_RING = RING;
        OC_SHOWN = SHOWN;
        OC_OFF = Mode::OFF.0;
        OC_OBSERVE = Mode::OBSERVE.0;
        OC_CANONICAL = Mode::CANONICAL.0;
        OC_TYPE_WARE = TYPE_WARE;
        OC_TYPE_MACRO = TYPE_MACRO;
        AO_IDS_PER_ROW = IDS_PER_ROW;
        AO_RING = CENSUS_RING;
        AO_MAX = CENSUS_ENTRIES;
        LL_NODES = NODES;
        LL_NAME = NAME_BYTES;
        LL_ROW_NAME = ROW_NAME_BYTES;
    }
    layouts {
        type oc_row_t = RowCells { ready: ready, tick: tick, ptr: ptr, site: site, count: count, name: name, moved: moved };
        type ao_row_t = CensusRowCells {
            ids: ids, at: at, total: total, part: part, count: count, when: when, kind: kind, partial: partial
        };
        type ao_entry_t = Entry { address: address, id: id };
    }
    c_includes {
        "determinism/scripts/order_canon/c_kept.h";
        "determinism/scripts/order_canon/c_kept_arm.h";
    }
}
