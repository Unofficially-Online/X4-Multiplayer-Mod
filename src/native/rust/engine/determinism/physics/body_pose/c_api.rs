//! What the C unit sees of body pose while C code still reads it (tools/dev/rust_shell.py), the hooks X4 calls
//! through the stubs, and the calls into X4 with raw pointers.
use core::ffi::c_void;

use crate::perf::sector_owner::greetings;
use crate::win_ffi::c_long;
use x4::c::{Volatile, c_char, c_int, c_uint, flag};
use x4::data::{component, destructible, navigation_agent, npc, positional, thread_state};
use x4::hook::Code;
use x4::{Address, Row};

use super::calls_resolve::{Call, Context, call_from_x4, call_resolve, is_on};
use super::departures::{departed_at, departing};
use super::dodge;
use super::lua_export;
use super::original_view_write::{original_write, overlaps};
use super::sites_arm::{
    active_state, arm, check, nav_state, owned, pinned, refs_state, restore, site_state, site_state_at,
};
use super::state::STATE;
use super::status_write::{row_text_write, rows_count, status_write};
use super::types::{
    ACTIVE_BYTES, AlignedMatrix, MINING_CALL, Mode, NAV_HIT_CALL, NAV_LAYER, NAV_LAYER_BYTES, NAV_SHIP_CALL,
    NAV_WALK_BYTES, NAV_WALK1, NAV_WALK2, NEAR_METRES, PortableRef, REFS, REFS_BYTES, RING, ROWS_PER_TICK,
    RowCells, SITE_CREATE, SITE_GREET, SITE_MINING, SITE_NAV_HIT, SITE_NAV_SHIP, SITE_NPC, SITES,
    STOP_REASON, row_kind,
};

/// X4's hierarchy transform: (a, out[16], b, flag) -> result (C's ptf_hier_fn).
pub type HierFn = extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void;
/// X4's GetTransformRelativeTo: (a, m[16], time, b, flag) (C's ptf_gtr_fn).
pub type GtrFn = extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8);
/// X4's copy of a radar unit's contacts: (unit, list) (dodge.rs).
type CopyFn = extern "C" fn(*mut c_void, *mut c_void);
/// A test's stand-in for the hierarchy transform (None in the game).
pub type HierNative = Option<HierFn>;
/// A test's stand-in for GetTransformRelativeTo (None in the game).
pub type GtrNative = Option<GtrFn>;

/// X4's call (or the test's) on X4's own buffer `out`: its result.
pub fn hier_call(native: HierFn, a: Address, out: Address, b: Address, flag: u64) -> Address {
    let result = native(a.as_c().cast(), out.as_c().cast(), b.as_c().cast(), flag);
    Address::new(result as usize)
}

/// X4's call (or the test's) into our matrix `m`; its result is not used (C ignores it).
pub fn hier_call_into(native: HierFn, a: Address, m: &mut AlignedMatrix, b: Address, flag: u64) {
    let _ = native(a.as_c().cast(), m.0.as_mut_ptr(), b.as_c().cast(), flag);
}

/// GetTransformRelativeTo of `a` in `b`'s frame at `time` into `m` (X4 reads and writes it).
pub fn gtr_call(gtr: GtrFn, a: Address, m: &mut AlignedMatrix, time: f64, b: Address) {
    gtr(a.as_c().cast(), m.0.as_mut_ptr(), time, b.as_c().cast(), 0);
}

/// The hierarchy transform: the test's stand-in, else X4's.
pub fn hier_function() -> HierFn {
    STATE.tests.hier_native.get().unwrap_or_else(|| {
        x4::image::address(component::proposed::function::GET_WORLD_TRANSFORM.rva)
            .as_c_fn::<HierFn>()
            .expect("the hierarchy transform")
    })
}

/// GetTransformRelativeTo: the test's stand-in, else X4's.
pub fn gtr_function() -> GtrFn {
    STATE.tests.gtr_native.get().unwrap_or_else(|| {
        x4::image::address(component::function::TRANSFORM_RELATIVE_TO.rva)
            .as_c_fn::<GtrFn>()
            .expect("GetTransformRelativeTo")
    })
}

/// Path transforms' portable reference of a component (C's ptf_ref).
pub fn ref_read(component: Address) -> PortableRef {
    ref_read_c(component)
}

/// pilot_slots' canonical form of a controller vtable.
pub fn canonical_vtable(vtable: usize) -> usize {
    canonical_vtable_c(vtable)
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// view_points' 4-byte compare-and-swap of X4's code at `rva` (outside the patch registry).
pub fn view_cas_bytes(rva: u32, expected: &[u8; 4], value: &[u8; 4]) -> bool {
    view_cas_bytes_c(rva, expected, value) != 0
}

/// view_points' compare-and-swap of the view word test's 10 bytes at `rva`.
pub fn view_cas_bytes_active(rva: u32, expected: &[u8; ACTIVE_BYTES], value: &[u8; ACTIVE_BYTES]) -> bool {
    view_cas_bytes_active_c(rva, expected, value) != 0
}

/// view_points' compare-and-swap of a pathing view word test's 10 bytes at `rva`
/// (native_gate_body_pose_refs).
pub fn view_cas_bytes_refs(rva: u32, expected: &[u8; REFS_BYTES], value: &[u8; REFS_BYTES]) -> bool {
    view_cas_bytes_active_c(rva, expected, value) != 0
}

/// view_points' compare-and-swap of a 12-byte NavCtrl::slot33 walk hop patch at `rva`.
pub fn view_cas_bytes_nav_walk(
    rva: u32,
    expected: &[u8; NAV_WALK_BYTES],
    value: &[u8; NAV_WALK_BYTES],
) -> bool {
    view_cas_bytes_nav_walk_c(rva, expected, value) != 0
}

/// The call X4 made at site `site`.
fn hook_call(site: u32, a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    let call = Call {
        site,
        a: Address::new(a as usize),
        out: Address::new(out as usize),
        b: Address::new(b as usize),
        flag,
    };
    call_from_x4(&call).as_c().cast()
}

/// Hook of CreateBody's site (C's bpose_hook).
extern "C" fn bpose_hook(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(SITE_CREATE, a, out, b, flag)
}

/// Hook of the greeting test's player site (C's bpose_hook_greet).
extern "C" fn bpose_hook_greet(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(SITE_GREET, a, out, b, flag)
}

/// Hook of the greeting test's npc site (C's bpose_hook_npc).
extern "C" fn bpose_hook_npc(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    greetings::sees(Address::new(a as usize));
    hook_call(SITE_NPC, a, out, b, flag)
}

/// MiningNode surface query in simulation coordinates.
extern "C" fn bpose_hook_mining(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(SITE_MINING, a, out, b, flag)
}

/// NavigationController::vfunc33 ship->zone obstacle probe transform (r9b = 1).
extern "C" fn bpose_hook_nav_ship(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(SITE_NAV_SHIP, a, out, b, flag)
}

/// NavigationController::vfunc33 raycast hit_comp->zone obstacle probe transform (r9b = 0).
extern "C" fn bpose_hook_nav_hit(a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64) -> *mut c_void {
    hook_call(SITE_NAV_HIT, a, out, b, flag)
}

/// X4's own copy at `rva` of the contacts of `unit` into `list`.
pub fn copy_call(rva: u32, unit: Address, list: Address) {
    let copy = x4::image::address(rva).as_c_fn::<CopyFn>().expect("X4's contact copy");
    copy(unit.as_c().cast(), list.as_c().cast());
}

/// Hook of the dodge list's refresh.
extern "C" fn dodge_hook_refresh(unit: *mut c_void, list: *mut c_void) {
    dodge::copied(0, Address::new(unit as usize), Address::new(list as usize));
}

/// Hook of the radar's publish, the contacts found.
extern "C" fn dodge_hook_found(unit: *mut c_void, list: *mut c_void) {
    dodge::copied(1, Address::new(unit as usize), Address::new(list as usize));
}

/// Hook of the radar's publish, the second list.
extern "C" fn dodge_hook_second(unit: *mut c_void, list: *mut c_void) {
    dodge::copied(2, Address::new(unit as usize), Address::new(list as usize));
}

/// The hook of dodge.rs's call `i`.
pub fn copy_hook(i: usize) -> Code {
    let hook: CopyFn = match i {
        0 => dodge_hook_refresh,
        1 => dodge_hook_found,
        _ => dodge_hook_second,
    };
    Code::of::<CopyFn>(hook)
}

/// The transform hooks followed by the contact test.
pub fn hook_code(i: usize) -> Code {
    let hook: HierFn = match i {
        0 => bpose_hook,
        1 => bpose_hook_greet,
        2 => bpose_hook_npc,
        3 => bpose_hook_mining,
        4 => bpose_hook_nav_ship,
        5 => bpose_hook_nav_hit,
        _ => return Code::from_c(dock_hook_c()).expect("dock contact hook"),
    };
    Code::of::<HierFn>(hook)
}

/// C's bpose_call_using: one call with the context a C test gives.
#[allow(clippy::too_many_arguments)]
fn call_using(
    site: c_uint,
    a: *mut c_void,
    out: *mut f32,
    b: *mut c_void,
    flag: u64,
    moveworker: c_int,
    tls: *const u8,
    native: HierNative,
    gtr: GtrNative,
) -> *mut c_void {
    let call = Call {
        site,
        a: Address::new(a as usize),
        out: Address::new(out as usize),
        b: Address::new(b as usize),
        flag,
    };
    let context = Context {
        moveworker: moveworker != 0,
        tls: Address::new(tls as usize),
        native: native.expect("bpose_call_using: native"),
        gtr: gtr.expect("bpose_call_using: gtr"),
    };
    call_resolve(&call, &context).as_c().cast()
}

/// C's bpose_row_text: the row of an index into `out` (begun as C's status_begin before the checks).
fn row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let count = rows_count();
    let mut row = Row::begin_c(out, capacity);
    row_text_write(index, count, &mut row)
}

/// Both mining call blocks and the dock speed predicate must match.
pub fn extra_pins() -> bool {
    extra_pins_c() != 0
}

/// Build the displacement to the fifth stub.
pub fn dock_code() -> bool {
    dock_code_c() != 0
}

/// The dock predicate is original (0), ours (1) or foreign (-1).
pub fn dock_state() -> i32 {
    dock_state_c()
}

/// Compare and swap the dock predicate.
pub fn dock_install() -> bool {
    dock_install_c() != 0
}

/// Restore only a predicate that is still ours.
pub fn dock_restore() -> bool {
    dock_restore_c() != 0
}

/// Clear the two departure ticks and counters before swapping the calls.
pub fn dock_reset() {
    super::departures::reset();
    dock_reset_c();
}

/// Does the range include bytes of the replaced predicate?
pub fn dock_overlaps(a: usize, b: usize) -> bool {
    dock_overlaps_c(a, b) != 0
}

/// Supply original bytes for pin checks.
pub fn dock_original(a: usize, copy: &mut [u8]) {
    dock_original_c(a, copy.as_mut_ptr(), copy.len());
}

/// Contact tests forced and contact tests changed.
pub fn undocks() -> (i64, i64) {
    (undocks_c(), changes_c())
}

x4::c_api! {
    module "determinism/physics/body_pose" prefix x4bpose;
    state {
        bpose_hier_native: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void> =
            STATE.tests.hier_native;
        bpose_gtr_native: Option<extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8)> =
            STATE.tests.gtr_native;
        bpose_test_tls: Address = STATE.tests.tls;
        bpose_active_original: [u8; 10] = STATE.active_bytes.original;
        bpose_active_patched: [u8; 10] = STATE.active_bytes.patched;
        bpose_mode: c_int = STATE.mode;
        bpose_installed: c_int = STATE.installed;
        bpose_restored: c_int = STATE.restored;
        bpose_done: c_int = STATE.done;
        bpose_active_done: c_int = STATE.active_done;
        bpose_nav_done: c_int = STATE.nav_done;
        bpose_active: Volatile<c_long> = STATE.active;
        bpose_refs_original: [u8; 10] = STATE.refs_bytes.original;
        bpose_refs_patched: [u8; 10] = STATE.refs_bytes.patched;
        bpose_refs: c_int = STATE.refs;
        bpose_refs_done: c_int = STATE.refs_done;
        bpose_page: *mut u8 = STATE.page;
        bpose_stage: *const c_char = STATE.stage;
        bpose_calls: Volatile<i64> = STATE.counts.calls;
        bpose_outside: Volatile<i64> = STATE.counts.outside;
        bpose_trivial: Volatile<i64> = STATE.counts.trivial;
        bpose_other: Volatile<i64> = STATE.counts.other;
        bpose_diverted: Volatile<i64> = STATE.counts.diverted;
        bpose_differs: Volatile<i64> = STATE.counts.differs;
        bpose_failures: Volatile<i64> = STATE.counts.failures;
        bpose_rows: Volatile<i64> = STATE.counts.rows;
        bpose_dropped: Volatile<i64> = STATE.counts.dropped;
        bpose_tick_rows: Volatile<i64> = STATE.counts.tick_rows;
        bpose_active_differs: Volatile<i64> = STATE.counts.active_differs;
        bpose_site_diverted: [Volatile<i64>; 6] = STATE.counts.site_diverted;
        bpose_site_differs: [Volatile<i64>; 6] = STATE.counts.site_differs;
        bpose_last_time: f64 = STATE.last_time;
        bpose_ring: *mut RowCells = STATE.ring;
    }
    functions {
        fn bpose_on() -> c_int = flag(is_on());
        fn bpose_departing(id: u64, tick: u64, undock: c_int) -> c_int =
            flag(departing(id, tick, undock != 0));
        fn bpose_departed_at(tick: u64, ids: *mut u64, capacity: c_uint) -> c_uint =
            departed_at(tick, x4::c::slice_mut(ids, capacity as usize)) as c_uint;
        fn bpose_arm(mode: c_int) -> c_int = flag(arm(Mode(mode)));
        fn bpose_restore() = restore();
        fn bpose_check() -> c_int = flag(check());
        fn bpose_owned() -> c_int = flag(owned());
        fn bpose_pinned() -> c_int = flag(pinned());
        fn bpose_site_state_at(i: c_uint) -> c_int = site_state_at(i as usize).to_c();
        fn bpose_site_state() -> c_int = site_state().to_c();
        fn bpose_active_state() -> c_int = active_state().to_c();
        fn bpose_refs_state() -> c_int = refs_state().to_c();
        fn bpose_nav_state() -> c_int = nav_state().to_c();
        fn bpose_call_using(site: c_uint, a: *mut c_void, out: *mut f32, b: *mut c_void, flag: u64,
            moveworker: c_int, tls: *const u8,
            native: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, u64) -> *mut c_void>,
            gtr: Option<extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8)>)
            -> *mut c_void = call_using(site, a, out, b, flag, moveworker, tls, native, gtr);
        fn bpose_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(Address::new(source as usize), bytes));
        fn bpose_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            original_write(Address::new(source as usize), bytes, x4::c::slice_mut(copy.cast::<u8>(), bytes));
        fn bpose_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = row_text(index, out, capacity);
        fn bpose_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write(&mut row)
        };
    }
    lua {
        lua_body_pose = lua_export::body_pose;
        lua_body_pose_refs = lua_export::body_pose_refs;
        lua_body_pose_status = lua_export::body_pose_status;
        lua_body_pose_row = lua_export::body_pose_row;
    }
    imports {
        fn extra_pins_c() -> c_int =
            "hash_ok(X4P(BPOSE_MINING_PICK),BPOSE_MINING_PICK_SIZE,BPOSE_MINING_PICK_SHA) && hash_ok(X4P(BPOSE_MINING_CALL),BPOSE_MINING_CALL_SIZE,BPOSE_MINING_CALL_SHA) && hash_ok(X4P(BPOSE_DOCK_TEST)-6,24,BPOSE_DOCK_HEAD_SHA) && hash_ok(X4P(BPOSE_NAV_SHIP_CALL),BPOSE_NAV_SHIP_CALL_SIZE,BPOSE_NAV_SHIP_CALL_SHA) && hash_ok(X4P(BPOSE_NAV_HIT_CALL),BPOSE_NAV_HIT_CALL_SIZE,BPOSE_NAV_HIT_CALL_SHA) && hash_ok(X4P(BPOSE_NAV_WALK1),BPOSE_NAV_WALK1_PIN_SIZE,BPOSE_NAV_WALK1_PIN_SHA) && hash_ok(X4P(BPOSE_NAV_WALK2),BPOSE_NAV_WALK2_PIN_SIZE,BPOSE_NAV_WALK2_PIN_SHA) && hash_ok(X4P(BPOSE_NAV_LAYER),BPOSE_NAV_LAYER_PIN_SIZE,BPOSE_NAV_LAYER_PIN_SHA)";
        fn dock_code_c() -> c_int = "bpose_dock_code()";
        fn dock_state_c() -> c_int = "bpose_dock_state()";
        fn dock_hook_c() -> *const c_void = "(const void *)bpose_dock_contact";
        fn dock_install_c() -> c_int = "bpose_dock_install()";
        fn dock_restore_c() -> c_int = "bpose_dock_restore()";
        fn dock_reset_c() = "bpose_dock_reset()";
        fn dock_leaving_c(ship: *const u8) -> c_int = "bpose_dock_leaving(ship)";
        fn dock_overlaps_c(a: usize, b: usize) -> c_int = "bpose_dock_overlaps(a,b)";
        fn dock_original_c(a: usize, copy: *mut u8, bytes: usize) = "bpose_dock_original_copy(a,copy,bytes)";
        fn undocks_c() -> i64 = "bpose_undocks";
        fn changes_c() -> i64 = "bpose_undock_changes";
        fn ref_read_c(component: Address) -> PortableRef = "ptf_ref(component)";
        fn canonical_vtable_c(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn view_cas_bytes_c(rva: c_uint, expected: &[u8; 4], value: &[u8; 4]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 4)";
        fn view_cas_bytes_active_c(rva: c_uint, expected: &[u8; 10], value: &[u8; 10]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 10)";
        fn view_cas_bytes_nav_walk_c(rva: c_uint, expected: &[u8; 12], value: &[u8; 12]) -> c_int =
            "view_cas_bytes(rva, *expected, *value, 12)";
    }
    constants {
        BPOSE_SITES = SITES;
        BPOSE_SITE_CREATE = SITE_CREATE;
        BPOSE_SITE_GREET = SITE_GREET;
        BPOSE_SITE_NPC = SITE_NPC;
        BPOSE_SITE_MINING = SITE_MINING;
        BPOSE_SITE_NAV_SHIP = SITE_NAV_SHIP;
        BPOSE_SITE_NAV_HIT = SITE_NAV_HIT;
        BPOSE_MINING_SITE = MINING_CALL;
        BPOSE_NAV_SHIP_SITE = NAV_SHIP_CALL;
        BPOSE_NAV_HIT_SITE = NAV_HIT_CALL;
        BPOSE_NAV_WALK1 = NAV_WALK1;
        BPOSE_NAV_WALK2 = NAV_WALK2;
        BPOSE_NAV_WALK_SIZE = NAV_WALK_BYTES;
        BPOSE_NAV_LAYER = NAV_LAYER;
        BPOSE_NAV_LAYER_SIZE = NAV_LAYER_BYTES;
        BPOSE_RING = RING;
        BPOSE_ROWS_PER_TICK = ROWS_PER_TICK;
        BPOSE_STOP_REASON = STOP_REASON;
        BPOSE_NEAR = NEAR_METRES;
        BPOSE_ACTIVE_SIZE = ACTIVE_BYTES;
        BPOSE_REFS = REFS;
        BPOSE_REFS_SIZE = REFS_BYTES;
        BPOSE_OFF = Mode::OFF.0;
        BPOSE_SIM = Mode::SIM.0;
        BPOSE_OBSERVE = Mode::OBSERVE.0;
        BPOSE_ROW_SIM = row_kind::SIM;
        BPOSE_ROW_OBSERVE = row_kind::OBSERVE;
        BPOSE_ROW_OTHER = row_kind::OTHER;
        BPOSE_ROW_NEAR = row_kind::NEAR;
        BPOSE_SITE = destructible::proposed::site::CREATE_BODY_VIEW_TRANSFORM_CALL.rva;
        BPOSE_GREET_SITE = npc::proposed::site::GREETING_TEST_PLAYER_TRANSFORM_CALL_6C579D.rva;
        BPOSE_NPC_SITE = npc::proposed::site::GREETING_TEST_NPC_TRANSFORM_CALL.rva;
        BPOSE_ACTIVE = npc::proposed::site::GREETING_TEST_VIEW_WORD_TEST.rva;
        BPOSE_REFS_SET = navigation_agent::proposed::site::SET_REFERENCE_VIEW_WORD_TEST.rva;
        BPOSE_REFS_CHECK = navigation_agent::proposed::site::CHECK_PATH_TARGETS_VIEW_WORD_TEST.rva;
        BPOSE_CREATE = destructible::proposed::pin::CREATE_BODY_WHOLE.rva;
        BPOSE_CREATE_SIZE = destructible::proposed::pin::CREATE_BODY_WHOLE.size;
        BPOSE_GREET = npc::proposed::pin::GREETING_TEST_HEAD.rva;
        BPOSE_GREET_HEAD_SIZE = npc::proposed::pin::GREETING_TEST_HEAD.size;
        BPOSE_GREET_CALL = npc::proposed::pin::GREETING_TEST_PLAYER_TRANSFORM_CALL.rva;
        BPOSE_GREET_CALL_SIZE = npc::proposed::pin::GREETING_TEST_PLAYER_TRANSFORM_CALL.size;
        BPOSE_NPC_CALL = npc::proposed::pin::GREETING_TEST_NPC_TRANSFORM_SETUP.rva;
        BPOSE_NPC_CALL_SIZE = npc::proposed::pin::GREETING_TEST_NPC_TRANSFORM_SETUP.size;
        BPOSE_LIVE_ACTIVE = component::IN_UNIVERSE.offset;
        BPOSE_VIEW_WORD = component::VIEW_BANK_FLAGS;
        BPOSE_VIEW_MOVEWORKER = component::global::VIEW_CACHE_LATEST_INDEX.rva;
        BPOSE_VIEW_FRAME = component::global::VIEW_CACHE_INDEX.rva;
        BPOSE_TLS_INIT = thread_state::INITIALIZED;
        BPOSE_TLS_TIME = thread_state::GAME_TIME;
        PTF_HIER = component::proposed::function::GET_WORLD_TRANSFORM.rva;
        PTF_HIER_SIZE = component::proposed::function::GET_WORLD_TRANSFORM.size;
        PTF_GTR = component::function::TRANSFORM_RELATIVE_TO.rva;
        PTF_GTR_SIZE = component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE.size;
        PTF_CONTROLLER = positional::MOVEMENT_CONTROLLER;
        PTF_TLS_VIEW = thread_state::VIEW_SELECTOR;
    }
    layouts {
        type ptf_ref_t = PortableRef { key: key, klass: klass, depth: depth };
        type bpose_row_t = RowCells {
            ready: ready, tick: tick, kind: kind, site: site, a: a, b: b, ctrl_vt: ctrl_vt, time: time, sim: sim,
            native: native
        };
    }
    c_includes {
        "determinism/physics/body_pose/dock_contact.h";
    }
}
