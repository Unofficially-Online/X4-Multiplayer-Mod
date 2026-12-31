//! What the C unit sees of temporary zones local while C code still reads it (tools/dev/rust_shell.py): its state
//! for gate.c and the tests, the two hooks X4 enters through the stubs (return-address entries under their C
//! names), the decisions with the calls of X4's functions, the pins, arming, check, restore and status. X4's entry
//! bytes stay C (types.h); the runtime IDs' rules, the presentation, the UI replay and guidance_local are imports.
use core::ffi::c_void;

use crate::win_ffi::{c_long, c_ulong};
use x4::c::{Volatile, Word, c_char, c_int, c_uint, flag, slice};
use x4::data::{export, galaxy, map, mission_objective, sector, zone_registry};
use x4::facts::Function;
use x4::hook::Code;
use x4::{Address, CText, image};

use super::callers_resolve::{caller_of, finder_of};
use super::creates_filter::create_filter;
use super::entries_install::{arm, intact, restore};
use super::holds;
use super::lua_export;
use super::pins_verify::pins_verify;
use super::stamps_filter::stamp_filter;
use super::state::STATE;
use super::status_write::status_write;
use super::types::{
    Answer, CALLERS, CREATE_HEAD_BYTES, CREATE_STUB, CREATE_TRAMPOLINE, Caller, CreateFn, FIND_BYTES,
    FINDERS, FRAMES, Finder, LocalFn, PAGE_BYTES, STAMP_HEAD_BYTES, STAMP_STUB, STAMP_STUB_HEAD_BYTES,
    STAMP_TRAMPOLINE, StampFn,
};
use crate::perf::sector_owner::put_down;
use crate::perf::sector_owner::safe::{does_not_keep, makes_none, own_zone};

/// N bytes of one of the C module's byte arrays, by its byte reader.
fn bytes_of<const N: usize>(byte: extern "C" fn(c_uint) -> u8) -> [u8; N] {
    core::array::from_fn(|i| byte(i as c_uint))
}

/// CreateTempZone's first two instructions as X4 has them (C's tzl_create_head).
pub fn create_head() -> [u8; CREATE_HEAD_BYTES] {
    bytes_of(create_head_byte)
}

/// The stamp's first instruction as X4 has it (C's tzl_stamp_head).
pub fn stamp_head() -> [u8; STAMP_HEAD_BYTES] {
    bytes_of(stamp_head_byte)
}

/// The stamp stub's first instruction, `mov rdx,rdi` (C's tzl_stamp_stub_head).
pub fn stamp_stub_head() -> [u8; STAMP_STUB_HEAD_BYTES] {
    bytes_of(stamp_stub_head_byte)
}

/// FindZoneAt's slot load, `mov rdi,rdx` (C's tzl_find_slot).
pub fn find_slot() -> [u8; FIND_BYTES] {
    bytes_of(find_slot_byte)
}

/// FindZoneAt's stamp load, `mov rcx,[rdi]` (C's tzl_find_stamp_load).
pub fn find_stamp_load() -> [u8; FIND_BYTES] {
    bytes_of(find_stamp_load_byte)
}

/// C's hash_ok(X4B(base, pin's RVA), pin's size, pin's SHA): the pinned bytes in the image at `base`.
pub fn pin_holds_in(base: Address, pin: &'static Function) -> bool {
    x4::mem::hash_ok_at(image::address_in(base, pin.rva).as_c(), pin.size, pin.sha())
}

/// The create hook's code (C's `(void *)tzl_create_hook`: the shell's name of the Rust entry).
pub fn create_hook_code() -> Code {
    Code::from_c(create_hook_c().as_c().cast()).expect("tzl_create_hook")
}

/// The stamp hook's code (C's `(void *)tzl_stamp_hook`).
pub fn stamp_hook_code() -> Code {
    Code::from_c(stamp_hook_c().as_c().cast()).expect("tzl_stamp_hook")
}

/// The runtime IDs' local lists are on (C's `InterlockedCompareExchange(&rid_local_on, 0, 0)`).
pub fn runtime_ids_local_on() -> bool {
    runtime_ids_local_on_c() != 0
}

/// The runtime IDs are sealed (C's rid_sealed).
pub fn runtime_ids_sealed() -> bool {
    runtime_ids_sealed_c() != 0
}

/// This call's X4 frames as 9.00 RVAs, innermost first (C's `rid_frames_of(NULL, frames)`); the count.
pub fn frames_of(frames: &mut [u32; FRAMES]) -> usize {
    frames_of_c(frames) as usize
}

/// X4's frame thread (C's ui_thread).
pub fn ui_thread() -> u32 {
    ui_thread_c()
}

/// A presentation is open (C's interlocked read of pres_open).
pub fn presentation_open() -> bool {
    presentation_open_c() != 0
}

/// The UI replay's dispatch depth (C's interlocked read of uirep_dispatch_depth).
pub fn replay_dispatch_depth() -> i32 {
    replay_dispatch_depth_c()
}

/// The runtime IDs' scope thread (0: none).
pub fn runtime_ids_scope_thread() -> u32 {
    runtime_ids_scope_thread_c()
}

/// The runtime IDs' site rules route these frames to the UI (C's `rid_site_route(frames, count, probe) ==
/// RID_ROUTE_UI`, the probe flag read interlocked).
pub fn is_ui_route(frames: &[u32]) -> bool {
    ui_route_c(frames.as_ptr(), frames.len() as c_uint) != 0
}

/// guidance_local is on (C's interlocked read of glocal_on).
pub fn guidance_local_on() -> bool {
    guidance_local_on_c() != 0
}

/// guidance_local's route return (C's GLOCAL_ROUTE_RET).
pub fn guidance_route_return() -> u32 {
    guidance_route_return_c()
}

/// A C test's answer to "is the caller this client's own".
pub fn local_test_call(local: LocalFn) -> bool {
    local() != 0
}

/// C's tzl_create_impl: the decision, then X4's function (or the test's) where it is X4's call.
fn create_impl(
    original: CreateFn,
    from: usize,
    sector: *mut c_void,
    zone: *mut i64,
    pose: *const c_void,
) -> *mut i64 {
    match create_filter(Address::new(from), Address::new(sector as usize), Word::from_c(zone)) {
        Answer::Own => zone,
        Answer::X4 if makes_none(from, sector as usize) => {
            if let Some(zone) = Word::from_c(zone) {
                zone.set(0);
            }
            zone
        }
        Answer::X4 => {
            let to = own_zone(sector as usize, || original(sector, zone, pose).expose_provenance());
            put_down::made(from, sector as usize, to, pose.expose_provenance());
            core::ptr::with_exposed_provenance_mut(to)
        }
    }
}

/// C's tzl_stamp_impl: the decision, then X4's stamp (or the test's) where it is X4's call. FindZoneAt's stamp of a
/// zone that an owned sector's work found outside is left out.
fn stamp_impl(original: StampFn, from: usize, zone: *mut c_void, slot: *mut i64) -> u64 {
    let found = image::address(sector::proposed::FIND_ZONE_AT_RETURN_STAMP);
    match stamp_filter(Address::new(from), Address::new(zone as usize), Word::from_c(slot)) {
        Answer::Own => 0,
        Answer::X4 if Address::new(from) == found && does_not_keep(zone as usize) => 0,
        Answer::X4 => {
            holds::touched(Address::new(zone as usize), Address::new(from));
            original(zone)
        }
    }
}

/// The code at `offset` of the stubs' page as `F` (a trampoline into X4).
fn trampoline<F: x4::facts::CFn>(offset: u32) -> F {
    STATE
        .page
        .get()
        .and_then(|page| page.address_at(offset))
        .and_then(|code| code.as_c_fn::<F>())
        .expect("the trampoline on the stubs' page")
}

/// X4's CreateTempZone call entered through the stub (C's tzl_create_hook): X4's function is the trampoline.
fn create_hook(sector: *mut c_void, zone: *mut i64, pose: *const c_void, ret: Address) -> *mut i64 {
    let original = STATE.tests.create.get().unwrap_or_else(|| trampoline::<CreateFn>(CREATE_TRAMPOLINE));
    create_impl(original, ret.value(), sector, zone, pose)
}

/// X4's stamp call entered through the stub, FindZoneAt's slot in the second argument (C's tzl_stamp_hook).
fn stamp_hook(zone: *mut c_void, slot: *mut i64, ret: Address) -> u64 {
    let original = STATE.tests.stamp.get().unwrap_or_else(|| trampoline::<StampFn>(STAMP_TRAMPOLINE));
    stamp_impl(original, ret.value(), zone, slot)
}

x4::c_api! {
    module "determinism/navigation/tempzone_local" prefix x4tzl;
    state {
        tzl_on: Volatile<c_long> = STATE.on;
        tzl_installed: c_int = STATE.installed;
        tzl_why: CText = STATE.why;
        tzl_local_creates: [Volatile<i64>; 7] = STATE.counts.local_creates;
        tzl_stamps_skipped: Volatile<i64> = STATE.counts.stamps_skipped;
        tzl_sim_creates: Volatile<i64> = STATE.counts.sim_creates;
        tzl_last_tick: Volatile<i64> = STATE.counts.last_tick;
        tzl_last_site: Volatile<c_long> = STATE.counts.last_caller;
        tzl_found: [Volatile<i64>; 3] = STATE.counts.found;
        tzl_handoff: Volatile<c_long> = STATE.handoff;
        tzl_course_sector: Volatile<i64> = STATE.course_sector;
        tzl_course_seq: Volatile<i64> = STATE.course_sequence;
        tzl_create_test: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64> =
            STATE.tests.create;
        tzl_stamp_test: Option<extern "C" fn(*mut c_void) -> u64> = STATE.tests.stamp;
        tzl_local_test: Option<extern "C" fn() -> c_int> = STATE.tests.local;
        tzl_objective_test: c_int = STATE.tests.objective;
        tzl_finder_test: c_uint = STATE.tests.finder;
    }
    functions {
        fn tzl_site(from: usize, base: usize) -> c_uint =
            caller_of(Address::new(from), Address::new(base)).value();
        fn tzl_finder_of(frames: *const u32, count: c_uint) -> c_uint =
            finder_of(slice(frames, count as usize)).value();
        fn tzl_create_impl(
            original: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64>,
            from: usize,
            sector: *mut c_void,
            zone: *mut i64,
            pose: *const c_void
        ) -> *mut i64 = create_impl(original.expect("tzl_create_impl original"), from, sector, zone, pose);
        fn tzl_stamp_impl(
            original: Option<extern "C" fn(*mut c_void) -> u64>,
            from: usize,
            zone: *mut c_void,
            slot: *mut i64
        ) -> u64 = stamp_impl(original.expect("tzl_stamp_impl original"), from, zone, slot);
        #[return_address] fn tzl_create_hook(
            sector: *mut c_void,
            zone: *mut i64,
            pose: *const c_void,
            ret: Address
        ) -> *mut i64 = create_hook(sector, zone, pose, ret);
        #[return_address] fn tzl_stamp_hook(zone: *mut c_void, slot: *mut i64, ret: Address) -> u64 =
            stamp_hook(zone, slot, ret);
        fn tzl_pins(base: *const u8) -> c_int = flag(pins_verify(Address::new(base as usize)));
        fn tzl_arm() -> c_int = flag(arm());
        fn tzl_intact() -> c_int = flag(intact());
        fn tzl_restore() = restore();
        fn tzl_status(out: *mut c_char, capacity: usize) -> c_int = x4::c::row(out, capacity, status_write);
    }
    lua {
        lua_tempzone_local = lua_export::tempzone_local;
        lua_tempzone_local_status = lua_export::tempzone_local_status;
        lua_tempzone_local_course = lua_export::tempzone_local_course;
    }
    imports {
        fn create_head_byte(i: c_uint) -> u8 = "tzl_create_head[i]";
        fn stamp_head_byte(i: c_uint) -> u8 = "tzl_stamp_head[i]";
        fn stamp_stub_head_byte(i: c_uint) -> u8 = "tzl_stamp_stub_head[i]";
        fn find_slot_byte(i: c_uint) -> u8 = "tzl_find_slot[i]";
        fn find_stamp_load_byte(i: c_uint) -> u8 = "tzl_find_stamp_load[i]";
        fn create_hook_c() -> Address = "(unsigned char *)(void *)tzl_create_hook";
        fn stamp_hook_c() -> Address = "(unsigned char *)(void *)tzl_stamp_hook";
        fn runtime_ids_local_on_c() -> c_long = "InterlockedCompareExchange(&rid_local_on, 0, 0)";
        fn runtime_ids_sealed_c() -> c_int = "(rid_sealed != 0)";
        fn frames_of_c(frames: &mut [u32; 126]) -> c_uint =
            "({ _Static_assert(RID_STACK == 126u, \"RID_STACK\"); rid_frames_of(NULL, *frames); })";
        fn ui_thread_c() -> c_ulong = "ui_thread";
        fn presentation_open_c() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn replay_dispatch_depth_c() -> c_long = "InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0)";
        fn runtime_ids_scope_thread_c() -> c_ulong = "(unsigned long)rid_scope_thread";
        fn ui_route_c(frames: *const u32, count: c_uint) -> c_int =
            "(rid_site_route(frames, count, InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0) == RID_ROUTE_UI)";
        fn guidance_local_on_c() -> c_long = "InterlockedCompareExchange(&glocal_on, 0, 0)";
        fn guidance_route_return_c() -> c_uint = "GLOCAL_ROUTE_RET";
    }
    constants {
        TZL_CREATE = sector::site::CREATE_TEMP_ZONE_POST_NOW.rva;
        TZL_CREATE_PIN = sector::proposed::pin::CREATE_TEMP_ZONE_POST_NOW_HEAD.size;
        TZL_ZONE_AT = export::proposed::function::GET_ZONE_AT.rva;
        TZL_ZONE_AT_SIZE = export::proposed::pin::GET_ZONE_AT_WHOLE.size;
        TZL_ZONE_AT_RET = export::proposed::GET_ZONE_AT_RETURN_CREATE;
        TZL_ZONE_AT_FIND_RET = export::proposed::GET_ZONE_AT_RETURN_FIND;
        TZL_FIND = sector::function::FIND_ZONE_AT.rva;
        TZL_FIND_SLOT = sector::FIND_ZONE_AT_SLOT_LOAD;
        TZL_FIND_STAMP_CALL = sector::proposed::FIND_ZONE_AT_STAMP_LOAD;
        TZL_FIND_SIZE = sector::proposed::pin::FIND_ZONE_AT_WHOLE.size;
        TZL_FIND_STAMP_RET = sector::proposed::FIND_ZONE_AT_RETURN_STAMP;
        TZL_STAMP = zone_registry::function::TOUCH.rva;
        TZL_STAMP_SIZE = zone_registry::proposed::pin::TOUCH_WHOLE.size;
        TZL_MAP_RET = map::proposed::ORDER_DISPLAY_RETURN_CREATE;
        TZL_ROUTE_RET = galaxy::proposed::ROUTE_SEARCH_RETURN_CREATE;
        TZL_PLOT_RET = map::proposed::BUILD_PLOT_PLACEMENT_RETURN_CREATE;
        TZL_FINDMAKE = sector::proposed::function::FIND_OR_CREATE_ZONE_AT.rva;
        TZL_FINDMAKE_SIZE = sector::proposed::pin::FIND_OR_CREATE_ZONE_AT_WHOLE.size;
        TZL_FINDMAKE_RET = sector::proposed::FIND_OR_CREATE_ZONE_AT_RETURN_CREATE;
        TZL_FINDMAKE_FIND_RET = sector::proposed::FIND_OR_CREATE_ZONE_AT_RETURN_FIND;
        TZL_OBJECTIVE_RET = mission_objective::proposed::ROUTE_RETURN_FIND_OR_CREATE;
        TZL_OBJECTIVE_PIN = mission_objective::proposed::pin::ROUTE_FIND_OR_CREATE_CALL_WINDOW.rva;
        TZL_OBJECTIVE_PIN_SIZE = mission_objective::proposed::pin::ROUTE_FIND_OR_CREATE_CALL_WINDOW.size;
        TZL_PAGE = PAGE_BYTES;
        TZL_CREATE_STUB = CREATE_STUB;
        TZL_CREATE_TRAMPOLINE = CREATE_TRAMPOLINE;
        TZL_STAMP_STUB = STAMP_STUB;
        TZL_STAMP_TRAMPOLINE = STAMP_TRAMPOLINE;
        TZL_SITE_ZONE_AT = Caller::ZONE_AT.0;
        TZL_SITE_MAP = Caller::MAP.0;
        TZL_SITE_ROUTE = Caller::ROUTE.0;
        TZL_SITE_PLOT = Caller::PLOT.0;
        TZL_SITE_OTHER = Caller::OTHER.0;
        TZL_SITE_OBJECTIVE = Caller::OBJECTIVE.0;
        TZL_SITE_FINDMAKE = Caller::FINDMAKE.0;
        TZL_SITES = CALLERS;
        TZL_FINDER_OTHER = Finder::OTHER.0;
        TZL_FINDER_ZONE_AT = Finder::ZONE_AT.0;
        TZL_FINDER_FINDMAKE = Finder::FINDMAKE.0;
        TZL_FINDERS = FINDERS;
    }
}
