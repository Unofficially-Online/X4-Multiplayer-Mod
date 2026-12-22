//! What the C unit sees of Nav cadence while C code still reads it (tools/dev/rust_shell.py: nav.h's wrapper,
//! nav_player.h, the join's created-ID admission, gate.c and the tests) and the calls into the C neighbours.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::CText;
use x4::c::{Volatile, flag, put, refer, slice_mut};
use crate::win_ffi::c_long;
use x4::data::{navigation_controller, zone};
use x4::{Address, Component, Row, call, image};

use super::calls_count::{enter, leave, read_sample};
use super::deadlines_set::{created_tick, first_call, probe_first_call, set_params, set_probe};
use super::lua_export;
use super::pins_verify::{owned, verify_pins, verify_tick};
use super::rows_write::{read_count, write_counts, write_row, write_status};
use super::sites_install::{install_sites, swap};
use super::sites_read::{read_site, read_value, sites_are};
use super::sites_restore::restore;
use super::state::STATE;
use super::states_log::{log_row, read_state, set_watched, state_same};
use super::switches_arm::{arm, arm_params, arm_probe};
use super::types::{
    ACTOR_CAPACITY, CREATED_TICK_LIMIT, CREATED_TICK_SHIFT, Counts, PROBE_TABLE, RING, RingRow, SITES,
    SampleCells, ShipState, SiteRow, WATCH, mode, world_key,
};

/// The running image's base (C's `image`).
pub fn image_base() -> Address {
    Address::new(image::base() as usize)
}

/// The physics scene of a zone by Zone slot 943 (a pure getter); None when the entry is unreadable or NULL (C reads
/// it guarded through the vtable pointer it read for IsClass).
pub fn physics_scene_of(object: Component) -> Option<usize> {
    let get =
        call::vtable_entry::<extern "C" fn(*mut c_void) -> *mut c_void>(object, zone::slot::PHYSICS_SCENE)?;
    Some(get(object.ptr().cast()) as usize)
}

/// The game time of one gate step (core/tick.h).
pub fn step_dt() -> f64 {
    step_dt_c()
}

/// The portable key of runtime ID `runtime` and its kind (world_identity).
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// The saved ID of runtime ID `runtime`, 0 none (world_identity).
pub fn world_identity_lookup(runtime: u64) -> u64 {
    world_identity_lookup_c(runtime)
}

/// The nav module's hook is installed and X4's update entry still calls it.
pub fn nav_entry_owned() -> bool {
    nav_entry_owned_c() != 0
}

/// A Lua method may act now (gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// A controller pointer from C.
fn controller(at: *const u8) -> Address {
    Address::new(at as usize)
}

/// C's nav_cadence_fixture_state: `out` is written whole (C memsets it first; NULL faults in C).
fn fixture_state_c(at: *const u8, a: *const SampleCells, out: *mut ShipState) {
    assert!(!out.is_null(), "nav_cadence_fixture_state: out");
    let a = refer(a).expect("nav_cadence_fixture_state: a");
    put(out, read_state(controller(at), a));
}

/// C's nav_cadence_row: the row begun, then 0 past the written rows.
fn row_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    let count = read_count();
    if index as i64 >= count {
        return 0;
    }
    write_row(&mut row, index, count)
}

/// C's nav_first_call on a caller's table of PROBE_TABLE slots and its count.
fn first_call_c(table: *mut u64, count: *mut c_uint, key: u64) -> c_int {
    let count = slice_mut(count, 1).first_mut().expect("nav_first_call: count");
    assert!(!table.is_null(), "nav_first_call: table");
    first_call(slice_mut(table, PROBE_TABLE), count, key)
}

x4::c_api! {
    module "determinism/navigation/nav_cadence" prefix x4ncad;
    state {
        nav_cadence_sites: [SiteRow; 4] = STATE.sites;
        nav_cadence_mode: c_int = STATE.mode;
        nav_cadence_installed: c_int = STATE.installed;
        nav_cadence_restored: c_int = STATE.restored;
        nav_cadence_patched: c_int = STATE.patched;
        nav_cadence_active: Volatile<c_long> = STATE.active;
        nav_cadence_frame: [Counts; 2] = STATE.frame;
        nav_cadence_total: [Counts; 2] = STATE.total;
        nav_cadence_tick: u64 = STATE.tick;
        nav_cadence_first_now: u64 = STATE.first_now;
        nav_cadence_first_mid: u64 = STATE.first_mid;
        nav_cadence_unreadable: u64 = STATE.unreadable;
        nav_cadence_failures: Volatile<i64> = STATE.failures;
        nav_cadence_stage: CText = STATE.stage;
        nav_probe_table: [u64; 65536] = STATE.probe.table;
        nav_probe_count: c_uint = STATE.probe.count;
        nav_probe_armed: c_int = STATE.probe.armed;
        nav_probe_pins: u64 = STATE.probe.pins;
        nav_probe_inits: u64 = STATE.probe.inits;
        nav_probe_unmapped: u64 = STATE.probe.unmapped;
        nav_probe_first: u64 = STATE.probe.first;
        nav_probe_tick: u64 = STATE.probe.tick;
        nav_probe_frame_pins: u64 = STATE.probe.frame_pins;
        nav_probe_frame_inits: u64 = STATE.probe.frame_inits;
        nav_params_table: [u64; 65536] = STATE.params.table;
        nav_params_count: c_uint = STATE.params.count;
        nav_params_armed: c_int = STATE.params.armed;
        nav_params_pins: u64 = STATE.params.pins;
        nav_params_inits: u64 = STATE.params.inits;
        nav_params_unmapped: u64 = STATE.params.unmapped;
        nav_params_created: u64 = STATE.params.created;
        nav_params_first: u64 = STATE.params.first;
        nav_params_tick: u64 = STATE.params.tick;
        nav_params_frame_pins: u64 = STATE.params.frame_pins;
        nav_params_frame_inits: u64 = STATE.params.frame_inits;
        nav_cadence_last: [ShipState; ACTOR_CAPACITY] = STATE.rows.last;
        nav_cadence_watch_last: [ShipState; 128] = STATE.rows.watch_last;
        nav_cadence_seen: [u8; ACTOR_CAPACITY] = STATE.rows.seen;
        nav_cadence_watch_seen: [u8; 128] = STATE.rows.watch_seen;
        nav_cadence_watch_ids: [u64; 128] = STATE.rows.watch_ids;
        nav_cadence_watch_count: c_uint = STATE.rows.watch_count;
        nav_cadence_ring: [RingRow; 4096] = STATE.rows.ring;
        nav_cadence_rows: Volatile<i64> = STATE.rows.count;
    }
    functions {
        fn nav_cadence_value(i: c_uint, mode: c_int) -> u16 = read_value(i as usize, mode);
        fn nav_cadence_site(i: c_uint) -> u16 = read_site(i as usize);
        fn nav_cadence_pins() -> c_int = flag(verify_pins());
        fn nav_cadence_swap(i: c_uint, expected: u16, value: u16) -> c_int = flag(swap(i as usize, expected, value));
        fn nav_cadence_sites_are(mode: c_int) -> c_int = flag(sites_are(mode));
        fn nav_cadence_read(at: *const u8, c: *mut SampleCells) -> c_int =
            flag(read_sample(controller(at), refer(c.cast_const()).expect("nav_cadence_read: c")));
        fn nav_first_call(table: *mut u64, count: *mut c_uint, key: u64) -> c_int = first_call_c(table, count, key);
        fn nav_probe_first_call(key: u64) -> c_int = probe_first_call(key);
        fn nav_created_tick(key: u64) -> u64 = created_tick(key);
        fn nav_probe_apply(at: *const u8, time: f64) = set_probe(controller(at), time);
        fn nav_probe_arm() -> c_int = flag(arm_probe());
        fn nav_params_apply(at: *const u8, time: f64) = set_params(controller(at), time);
        fn nav_params_arm() -> c_int = flag(arm_params());
        fn nav_cadence_enter(at: *const c_void, time: f64, c: *mut SampleCells) =
            enter(Address::new(at as usize), time, refer(c.cast_const()).expect("nav_cadence_enter: c"));
        fn nav_cadence_fixture_state(at: *const u8, a: *const SampleCells, out: *mut ShipState) =
            fixture_state_c(at, a, out);
        fn nav_cadence_state_same(a: *const ShipState, b: *const ShipState) -> c_int =
            flag(state_same(refer(a).expect("nav_cadence_state_same: a"), refer(b).expect("nav_cadence_state_same: b")));
        fn nav_cadence_push(actor: c_uint, saved: u64, now: *const ShipState) =
            log_row(actor, saved, refer(now).expect("nav_cadence_push: now"));
        fn nav_cadence_watch_add(saved: u64) -> c_int = flag(set_watched(saved));
        fn nav_cadence_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_c(index, out, capacity);
        fn nav_cadence_leave(at: *const c_void, c: *const SampleCells, other: c_uint, actor: c_uint) =
            leave(Address::new(at as usize), refer(c).expect("nav_cadence_leave: c"), other, actor);
        fn nav_cadence_install_sites(mode: c_int) -> c_int = flag(install_sites(mode));
        fn nav_cadence_arm(mode: c_int) -> c_int = flag(arm(mode));
        fn nav_cadence_check() -> c_int = flag(verify_tick());
        fn nav_cadence_owned() -> c_int = flag(owned());
        fn nav_cadence_restore() = restore();
        fn nav_cadence_counts_text(out: *mut c_char, capacity: usize, c: *const Counts) -> c_int =
            write_counts(&mut Row::begin_c(out, capacity), refer(c).expect("nav_cadence_counts_text: c"));
        fn nav_cadence_status(out: *mut c_char, capacity: usize) -> c_int =
            write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_nav_cadence = lua_export::nav_cadence;
        lua_nav_cadence_row = lua_export::nav_cadence_row;
        lua_nav_cadence_watch = lua_export::nav_cadence_watch;
        lua_nav_probe_init = lua_export::nav_probe_init;
        lua_nav_params_init = lua_export::nav_params_init;
        lua_nav_cadence_status = lua_export::nav_cadence_status;
    }
    imports {
        fn step_dt_c() -> f64 = "gate_step_dt()";
        fn world_identity_key_c(runtime: u64, klass: &mut u32) -> u64 = "world_identity_key(runtime, klass)";
        fn world_identity_lookup_c(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn nav_entry_owned_c() -> c_int = "(nav_installed && *(void *volatile *)(X4P(NAV_ENTRY)) == (void *)nav_move)";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        NAV_F_OWNER = navigation_controller::OWNER;
        NAV_F_PROBE = navigation_controller::PROBE;
        NAV_CADENCE_SITES = SITES;
        NAV_CADENCE_PIN_A = navigation_controller::proposed::pin::UPDATE_PARAMS_SCHEDULE.rva;
        NAV_CADENCE_PIN_A_SIZE = navigation_controller::proposed::pin::UPDATE_PARAMS_SCHEDULE.size;
        NAV_CADENCE_PIN_B = navigation_controller::proposed::pin::UPDATE_PROBE_SCHEDULE.rva;
        NAV_CADENCE_PIN_B_SIZE = navigation_controller::proposed::pin::UPDATE_PROBE_SCHEDULE.size;
        NAV_CADENCE_OFF = mode::OFF;
        NAV_CADENCE_FAR = mode::FAR;
        NAV_CADENCE_EVERY = mode::EVERY;
        NAV_CADENCE_OBSERVE = mode::OBSERVE;
        NAV_PROBE_TABLE = PROBE_TABLE;
        NAV_CREATED_TICK_SHIFT = CREATED_TICK_SHIFT;
        NAV_CREATED_TICK_LIMIT = CREATED_TICK_LIMIT;
        NAV_CADENCE_RING = RING;
        NAV_CADENCE_WATCH = WATCH;
        ACTOR_CAPACITY = ACTOR_CAPACITY;
        WORLD_KEY_SAVED = world_key::SAVED;
        WORLD_KEY_CREATED = world_key::CREATED;
        WORLD_KEY_NONE = world_key::NONE;
    }
    layouts {
        type nav_cadence_site_t = SiteRow { rva: rva, original: original, distant: distant, every: every };
        type nav_cadence_counts = Counts { calls: calls, refresh: refresh, now: now, mid: mid, slow: slow };
        type nav_cadence_sample = SampleCells {
            time: time, params: params, probe: probe, params_on: params_on, probe_on: probe_on, valid: valid
        };
        type nav_cadence_state = ShipState {
            tick: tick, params: params, probe: probe, attention: attention, behaviour: behaviour,
            params_on: params_on, probe_on: probe_on, probe_present: probe_present, body: body,
            zone_scene: zone_scene, avoid: avoid
        };
        type nav_cadence_ring_t = RingRow { actor: actor, saved: saved, state: state };
    }
}
