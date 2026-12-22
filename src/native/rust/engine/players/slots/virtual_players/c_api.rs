//! What the C unit sees of virtual players (tools/dev/rust_shell.py): the state under its C names (the pilot slots,
//! pilot_join, own_predict, mission_owners, the kept C 'construct' part and the tests read and set it); gather,
//! exchange, the hashes, the scopes, arming, the passes and the rows under their C names; the kept C tables, pins
//! and 'construct' spike, and the gate's reads, counters and row helpers it asks for.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::*;
use crate::win_ffi::c_ulong;
use x4::data::{game, game_class, image, input, input_manager, player_controller, universe};
use x4::{Address, CText, Row, os};

use super::state::STATE;
use super::types::*;
use super::{
    census_read, handler_find, lua_export, observation_count, observe_arm, regions_read, regions_write,
    scope_set, status_write,
};

/// The calling thread's id (C's vpl_thread_fn type; the tests' stand-in).
pub type ThreadFn = extern "C" fn() -> c_ulong;

/// The calling thread's id (vpl_thread_now: the default of vpl_thread_fn).
pub extern "C" fn thread_now() -> c_ulong {
    os::thread_id()
}

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// The running image's base (C's `image`; NULL before the gate found it).
pub fn image() -> Address {
    at(x4::image::base())
}

/// One byte through sample_read; None when unreadable.
pub fn sample_byte(from: Address) -> Option<u8> {
    let mut value = 0u8;
    is(sample_read_u8(from, &mut value)).then_some(value)
}

/// Four bytes (C's int) through sample_read; None when unreadable.
pub fn sample_i32(from: Address) -> Option<i32> {
    let mut value = 0i32;
    is(sample_read_i32(from, &mut value)).then_some(value)
}

/// A pointer (8 bytes) through sample_read; None when unreadable.
pub fn sample_address(from: Address) -> Option<Address> {
    let mut value = Address::NULL;
    is(sample_read_address(from, &mut value)).then_some(value)
}

/// `out.len()` bytes through sample_read into `out`; false when any is unreadable.
pub fn sample_into(from: Address, out: &mut [u8]) -> bool {
    is(sample_read_bytes(from, out.as_mut_ptr(), out.len()))
}

/// The kept C region table (vpl_regions).
pub fn regions() -> &'static [Region] {
    refer_slice(regions_c(), REGIONS)
}

/// The kept C neighbour table (vpl_neighbours).
pub fn neighbours() -> &'static [Neighbour] {
    refer_slice(neighbours_c(), NEIGHBOURS)
}

/// Guard page `g`'s 9.00 RVA (vpl_guard_pages[g]).
pub fn guard_page(g: usize) -> u32 {
    guard_page_c(g as c_uint)
}

/// Handler `i`'s 9.00 RVA (vpl_handlers[i].rva).
pub fn handler_rva(i: usize) -> u32 {
    handler_rva_c(i as c_uint)
}

/// Handler `i`'s kind (vpl_handlers[i].kind).
pub fn handler_kind(i: usize) -> u32 {
    handler_kind_c(i as c_uint)
}

/// Class `c`'s name in the rows (vpl_class_names[c]).
pub fn class_name(c: usize) -> CText {
    class_name_c(c as c_uint)
}

/// Handler kind `c`'s name in the rows (vpl_handler_names[c]).
pub fn handler_name(c: usize) -> CText {
    handler_name_c(c as c_uint)
}

/// A runtime ID's portable key (world_created's world_identity_portable).
pub fn world_identity_portable(runtime: u64) -> u64 {
    portable_c(runtime)
}

/// The armed lookup's PlayerController for the game object at `game_at` (C calls vpl_e.controller unchecked).
pub fn controller_call(game_at: Address) -> Address {
    let lookup = STATE.env.get().controller.expect("vpl_e.controller");
    Address::new(lookup(Opaque::of_value(game_at.value())).value())
}

/// The 'construct' spike's part of a pass (kept C vps_pass): false stops the gate.
pub fn spike_pass(tick: u64, base_at: Address) -> bool {
    is(spike_pass_c(tick, base_at))
}

/// The 'construct' spike armed at `tick` (kept C vps_arm).
pub fn spike_arm(tick: u64) -> bool {
    is(spike_arm_c(tick))
}

/// The spike's part of the status row into `rest` (kept C vps_status): its length, 0 when it does not fit.
pub fn spike_status(rest: &mut [u8]) -> c_int {
    spike_status_c(rest.as_mut_ptr().cast::<c_char>(), rest.len())
}

/// The pins of the kept tables hold (kept C vpl_pins: checked once).
pub fn pins() -> bool {
    is(pins_c())
}

/// `bytes` as lowercase hex and a 0 into `out` (pilot_inputs' pilot_hex; `out` holds 2 * len + 1).
pub fn hex(bytes: &[u8], out: &mut [u8]) {
    assert!(out.len() > 2 * bytes.len(), "pilot_hex: out too small");
    hex_c(bytes.as_ptr(), bytes.len() as c_uint, out.as_mut_ptr().cast::<c_char>());
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// A text row of the old shape over a C buffer: the text starts empty (C's out[0] = 0), then `write`.
fn text_c(out: *mut c_char, capacity: usize, write: impl FnOnce(&mut Row<'_>) -> c_int) -> c_int {
    *slice_mut(out, 1).first_mut().expect("vpl text: NULL out") = 0;
    let mut row = Row::begin_c(out, capacity);
    write(&mut row)
}

/// The region a C caller passed (C reads it unchecked).
fn region_of<'a>(r: *const Region) -> &'a Region {
    refer(r).expect("vpl_region_hash: NULL region")
}

x4::c_api! {
    module "players/slots/virtual_players" prefix x4vpl;
    state {
        vpl_e: Env = STATE.env;
        vpl_armed: c_int = STATE.armed;
        vpl_census_done: c_int = STATE.census_done;
        vpl_stage: CText = STATE.stage;
        vpl_passes: u64 = STATE.passes;
        vpl_missing: u64 = STATE.missing;
        vpl_identity_changes: u64 = STATE.identity_changes;
        vpl_config_changes: u64 = STATE.config_changes;
        vpl_reentry_seen: u64 = STATE.reentry_seen;
        vpl_unbound: u64 = STATE.unbound;
        vpl_read_failures: u64 = STATE.read_failures;
        vpl_last_tick: u64 = STATE.last_tick;
        vpl_class_changes: [u64; VPL_CLASSES] = STATE.class_changes;
        vpl_class_hash: [u64; VPL_CLASSES] = STATE.class_hash;
        vpl_region_changes: [u64; VPL_REGION_COUNT] = STATE.region_changes;
        vpl_region_first: [u64; VPL_REGION_COUNT] = STATE.region_first;
        vpl_region_last: [u64; VPL_REGION_COUNT] = STATE.region_last;
        vpl_changed_mask: u64 = STATE.changed_mask;
        vpl_have_prev: c_int = STATE.have_prev;
        vpl_seen_player: Opaque = STATE.seen_player;
        vpl_seen_controller: Opaque = STATE.seen_controller;
        vpl_seen_component: Opaque = STATE.seen_component;
        vpl_undeclared_changes: u64 = STATE.undeclared_changes;
        vpl_census: [[c_uint; VPL_H_KINDS]; 3] = STATE.census;
        vpl_census_nodes: c_uint = STATE.census_nodes;
        vpl_census_list: [CensusEntry; VPL_CENSUS_LIST] = STATE.census_list;
        vpl_census_listed: c_uint = STATE.census_listed;
        vpl_census_dropped: c_uint = STATE.census_dropped;
        vpl_census_failures: c_uint = STATE.census_failures;
        vpl_stores: [Store; VPL_STORES] = STATE.stores;
        vpl_scope_slot: c_uint = STATE.scope_slot;
        vpl_scope_thread: c_ulong = STATE.scope_thread;
        vpl_scope_hash: u64 = STATE.scope_hash;
        vpl_scope_player: Address = STATE.scope_player;
        vpl_scope_opened: u64 = STATE.scope_opened;
        vpl_scope_refused: u64 = STATE.scope_refused;
        vpl_thread_fn: Option<extern "C" fn() -> c_ulong> = STATE.thread_fn;
    }
    functions {
        fn vpl_block_bytes(cls_mask: c_uint) -> c_int = regions_read::block_bytes(cls_mask);
        fn vpl_gather(base: *mut u8, player: *mut u8, cls_mask: c_uint, out: *mut u8, capacity: usize) -> c_int =
            regions_read::gather(at(base), at(player), cls_mask, slice_mut(out, capacity));
        fn vpl_exchange(base: *mut u8, player: *mut u8, cls_mask: c_uint, store: *mut u8, length: usize) -> c_int =
            regions_write::exchange(at(base), at(player), cls_mask, slice_mut(store, length));
        fn vpl_fnv(data: *const u8, n: usize, h: u64) -> u64 = regions_read::fnv(slice(data, n), h);
        fn vpl_region_hash(r: *const Region, bytes: *const u8, h: u64) -> u64 = {
            let region = region_of(r);
            regions_read::region_hash(region, slice(bytes, region.size as usize), h)
        };
        fn vpl_reentry_clear(base: *mut u8) -> c_int = flag(scope_set::reentry_clear(at(base)));
        fn vpl_store_init(slot: c_uint, base: *mut u8, player: *mut u8) -> c_int =
            flag(scope_set::store_init(slot, at(base), at(player)));
        fn vpl_enter(slot: c_uint, base: *mut u8, player: *mut u8, worker: c_ulong) -> c_int =
            flag(scope_set::enter(slot, at(base), at(player), worker));
        fn vpl_leave(base: *mut u8) -> c_int = flag(scope_set::leave(at(base)));
        fn vpl_thread_now() -> c_ulong = thread_now();
        fn vpl_handler_kind(handler: usize, base: *const u8) -> c_uint =
            handler_find::kind(Address::new(handler), at(base));
        fn vpl_arm_using(base: *mut u8, controller: Option<extern "C" fn(Opaque) -> Opaque>) -> c_int =
            flag(observe_arm::arm_using(at(base), controller));
        fn vpl_arm() -> c_int = flag(observe_arm::arm());
        fn vpl_census_take(base: *mut u8) -> c_int = flag(census_read::take(at(base)));
        fn vpl_pass_using(tick: u64, base: *mut u8) -> c_int = flag(observation_count::pass_using(tick, at(base)));
        fn vpl_pass(tick: u64) -> c_int = flag(observation_count::pass(tick));
        fn vpl_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::status(&mut row)
        };
        fn vpl_regions_text(out: *mut c_char, capacity: usize) -> c_int =
            text_c(out, capacity, status_write::regions_text);
        fn vpl_hashes_text(out: *mut c_char, capacity: usize) -> c_int =
            text_c(out, capacity, status_write::hashes_text);
        fn vpl_raw_text(cls: c_uint, out: *mut c_char, capacity: usize) -> c_int = {
            let out = slice_mut(out.cast::<u8>(), capacity);
            *out.first_mut().expect("vpl_raw_text: NULL out") = 0;
            status_write::raw_text(cls, out)
        };
        fn vpl_neighbours_text(out: *mut c_char, capacity: usize) -> c_int =
            text_c(out, capacity, status_write::neighbours_text);
        fn vpl_undeclared_text(out: *mut c_char, capacity: usize) -> c_int =
            text_c(out, capacity, status_write::undeclared_text);
        fn vpl_census_text(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::census_text(&mut row)
        };
    }
    lua {
        lua_virtual_players = lua_export::virtual_players;
        lua_virtual_players_status = lua_export::virtual_players_status;
        lua_virtual_players_regions = lua_export::virtual_players_regions;
        lua_virtual_players_undeclared = lua_export::virtual_players_undeclared;
        lua_virtual_players_neighbours = lua_export::virtual_players_neighbours;
        lua_virtual_players_map = lua_export::virtual_players_map;
        lua_virtual_players_hashes = lua_export::virtual_players_hashes;
        lua_virtual_players_raw = lua_export::virtual_players_raw;
    }
    imports {
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
        fn sample_read_u8(from: Address, out: &mut u8) -> c_int = "sample_read(from, out, 1)";
        fn sample_read_i32(from: Address, out: &mut i32) -> c_int = "sample_read(from, out, 4)";
        fn sample_read_address(from: Address, out: &mut Address) -> c_int = "sample_read(from, out, 8)";
        fn sample_read_bytes(from: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(from, out, bytes)";
        fn portable_c(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn hex_c(data: *const u8, size: c_uint, out: *mut c_char) = "pilot_hex(data, size, out)";
        fn regions_c() -> *const Region = "vpl_regions";
        fn neighbours_c() -> *const Neighbour = "vpl_neighbours";
        fn guard_page_c(g: c_uint) -> c_uint = "vpl_guard_pages[g]";
        fn handler_rva_c(i: c_uint) -> c_uint = "vpl_handlers[i].rva";
        fn handler_kind_c(i: c_uint) -> c_uint = "vpl_handlers[i].kind";
        fn class_name_c(c: c_uint) -> CText = "vpl_class_names[c]";
        fn handler_name_c(c: c_uint) -> CText = "vpl_handler_names[c]";
        fn pins_c() -> c_int = "vpl_pins()";
        fn spike_mode() -> c_int = "vps_mode";
        fn spike_pass_c(tick: u64, base: Address) -> c_int = "vps_pass(tick, base)";
        fn spike_arm_c(tick: u64) -> c_int = "vps_arm(tick)";
        fn spike_status_c(out: *mut c_char, capacity: usize) -> c_int = "vps_status(out, capacity)";
    }
    constants {
        VPL_SLOTS_MAX = SLOTS_MAX;
        VPL_STORES = VPL_STORES;
        VPL_BLOCK_MAX = BLOCK_MAX;
        VPL_GUARD_COUNT = GUARD_COUNT;
        VPL_CENSUS_LIST = CENSUS_LIST;
        VPL_REGION_COUNT = REGIONS;
        VPL_NEIGHBOUR_COUNT = NEIGHBOURS;
        VPL_HANDLER_COUNT = HANDLERS;
        VPL_SIM = class::SIM;
        VPL_DEVICE = class::DEVICE;
        VPL_LOCAL = class::LOCAL;
        VPL_OPTION = class::OPTION;
        VPL_SHARED = class::SHARED;
        VPL_CONFIG = class::CONFIG;
        VPL_CLASSES = class::CLASSES;
        VPL_BASE_IMAGE = base::IMAGE;
        VPL_BASE_PLAYER = base::PLAYER;
        VPL_H_UNKNOWN = handler::UNKNOWN;
        VPL_H_FLIGHT = handler::FLIGHT;
        VPL_H_PLAYER = handler::PLAYER;
        VPL_H_WEAPON = handler::WEAPON;
        VPL_H_HUD = handler::HUD;
        VPL_H_WALK = handler::WALK;
        VPL_H_CLIENT = handler::CLIENT;
        VPL_H_UI = handler::UI;
        VPL_H_ADDON = handler::ADDON;
        VPL_H_KINDS = handler::KINDS;
        VPL_UNIVERSE = universe::global::INSTANCE.rva;
        VPL_PLAYER_NONE = universe::global::NONE_PLAYER.rva;
        VPL_GAME = game_class::global::INSTANCE.rva;
        VPL_CONTROLLER_RVA = game::proposed::function::PLAYER_CONTROLLER.rva;
        VPL_CONTROLLER_VTABLE = player_controller::global::VTABLE.rva;
        VPL_INPUT = input::global::MANAGER.rva;
        VPL_MAPPING = input_manager::proposed::MAPPINGS;
        VPL_REENTRY = player_controller::global::UPDATE_REENTRY.rva;
        VPL_IMAGE_SPAN = image::rva::END;
    }
    layouts {
        type vpl_region = Region { base: base, cls: cls, offset: offset, size: size, name: name, pointer: pointer };
        type vpl_neighbour = Neighbour { offset: offset, size: size, name: name };
        type vpl_census_entry = CensusEntry { kind: kind, cls: cls, id: id, rva: rva };
        type vpl_store = Store { data: data, length: length, valid: valid };
        type vpl_env = Env { base: base, controller: controller };
    }
    c_includes {
        "players/slots/virtual_players/c_kept_tables.h";
        "players/slots/virtual_players/c_kept_pins.h";
        "players/slots/virtual_players/c_kept_construct.h";
        "players/slots/virtual_players/c_kept_construct_status.h";
        "players/slots/virtual_players/c_kept_construct_arm.h";
    }
}

/// C's VPL_CLASSES by its C name (an array length).
const VPL_CLASSES: usize = class::CLASSES;
/// C's VPL_REGION_COUNT by its C name (an array length).
const VPL_REGION_COUNT: usize = REGIONS;
/// C's VPL_H_KINDS by its C name (an array length).
const VPL_H_KINDS: usize = handler::KINDS;
/// C's VPL_CENSUS_LIST by its C name (an array length).
const VPL_CENSUS_LIST: usize = CENSUS_LIST;
/// The stores, slot 0 unused (C's VPL_STORES = VPL_SLOTS_MAX + 1).
const VPL_STORES: usize = SLOTS_MAX + 1;
