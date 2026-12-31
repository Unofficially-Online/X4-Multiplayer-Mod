//! What the C unit sees of offer discovery while its neighbours are C (tools/dev/rust_shell.py): the install, the
//! restore and the status part mission_owners calls, the Lua method gate.mpp_discovery, the pass pilot_slots calls, the entry X4
//! calls through the stub (under its C name: the tests call it and the stub takes its address), the pins, the
//! player and the check the tests call; the C it reads: its own state and the tests' stand-ins (C in both builds:
//! offer_discovery/types.h, offer_discovery/c_shared.h), the image and its pins, X4's routine and predicates through
//! their pointers, missions per player's owners and scopes, the slots, the mission manager's list, read_local.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_ulong;
use x4::c::*;
use x4::hook::Code;
use x4::mem::Plain;
use x4::{Address, CText};

use super::discovery_pass::{find_out, pass};
use super::entry_install::{install, intact, pins, restore};
use super::lua_export;
use super::offer_listed::{dispatch, map_mission, player};
use super::status_write::status;
use super::types::{
    ENTRY_PLACE, ENTRY_VALID, FLAG, HEAD, IS_CLASS, MAP_PATCH, MAP_SITE, MAP_STUB, MAP_STUB_SIZE, MEMORY,
    MEMORY_HAS, OFFERS_MAX, PATCH, PERIOD, PHASE, PLACE_CLASS, PLAYER, ROUTINE, STUB, TRAMPOLINE, UNIVERSE,
};

/// The hooked entry's type (X4's routine: offer entry -> listed).
type EntryFn = extern "C" fn(*mut c_void) -> u8;
/// The map mission filter's type (UniverseMapBehavior loop entry -> visible entry or NULL).
type MapMissionFn = extern "C" fn(*mut c_void) -> *mut c_void;

/// The address of the entry X4 reaches through the stub (C's `(const void *)ofd_entry`).
pub fn entry_address() -> usize {
    Code::of::<EntryFn>(c_functions::ofd_entry).as_c() as usize
}

/// The address of `ofd_map_mission` reached from `MAP_STUB` (C's `(const void *)ofd_map_mission`).
pub fn map_mission_address() -> usize {
    Code::of::<MapMissionFn>(c_functions::ofd_map_mission).as_c() as usize
}

/// The hook is installed (C's ofd_installed != 0).
pub fn installed() -> bool {
    installed_c() != 0
}

/// The installed flag as C keeps it (an int: the status row prints it).
pub fn installed_value() -> i32 {
    installed_c()
}

/// The installed flag set (C's 1 or 0).
pub fn installed_set(on: bool) {
    installed_set_c(flag(on));
}

/// `out` read from `from` as read_local reads (a guarded copy); false when the read failed.
pub fn read_local<T: Plain>(from: Address, out: &mut T) -> bool {
    read_local_c(from, (out as *mut T).cast(), size_of::<T>()) != 0
}

/// The bytes written at X4's entry (ofd_patched).
pub fn patched() -> [u8; PATCH] {
    let mut bytes = [0u8; PATCH];
    patched_get(bytes.as_mut_ptr());
    bytes
}

/// The bytes written at X4's entry, kept (ofd_patched).
pub fn patched_set(bytes: &[u8; PATCH]) {
    patched_set_c(bytes.as_ptr());
}

/// `value` in place of `expected` at X4's entry (view_points' compare-and-swap, five bytes); whether it was there.
pub fn entry_swap(expected: &[u8], value: &[u8]) -> bool {
    assert!(expected.len() == PATCH && value.len() == PATCH, "offer_discovery: five bytes");
    entry_swap_c(expected.as_ptr(), value.as_ptr()) != 0
}

/// The bytes written at UniverseMapBehavior's map loop site (ofd_map_patched).
pub fn map_patched() -> [u8; MAP_PATCH] {
    let mut bytes = [0u8; MAP_PATCH];
    map_patched_get(bytes.as_mut_ptr());
    bytes
}

/// The bytes written at UniverseMapBehavior's map loop site, kept (ofd_map_patched).
pub fn map_patched_set(bytes: &[u8; MAP_PATCH]) {
    map_patched_set_c(bytes.as_ptr());
}

/// `value` in place of `expected` at `MAP_SITE` (view_points' compare-and-swap, seven bytes); whether it was there.
pub fn map_swap(expected: &[u8], value: &[u8]) -> bool {
    assert!(expected.len() == MAP_PATCH && value.len() == MAP_PATCH, "offer_discovery: seven bytes");
    map_swap_c(expected.as_ptr(), value.as_ptr()) != 0
}

/// The map loop block's pin holds.
pub fn map_loop_pinned() -> bool {
    map_loop_pinned_c() != 0
}

/// The pass's thread (ofd_thread).
pub fn pass_thread() -> u32 {
    pass_thread_c()
}

/// The pass's thread set (ofd_thread).
pub fn pass_thread_set(thread: u32) {
    pass_thread_set_c(thread);
}

/// The image is loaded (C's `image`).
pub fn image_loaded() -> bool {
    image_loaded_c() != 0
}

/// The routine's pin holds.
pub fn routine_pinned() -> bool {
    routine_pinned_c() != 0
}

/// The two predicates' and the memory add's pins hold, in C's order.
pub fn predicates_pinned() -> bool {
    ancestor_pinned_c() != 0 && seen_pinned_c() != 0 && add_pinned_c() != 0
}

/// A test answers whose offer this is.
pub fn owner_test_set() -> bool {
    owner_test_set_c() != 0
}

/// Missions per player has owners counted (its rule applies).
pub fn owners_counted() -> bool {
    owners_counted_c() != 0
}

/// Missions per player is armed.
pub fn missions_armed() -> bool {
    missions_armed_c() != 0
}

/// A slot scope, the active mission's frame, the presence frame or the A1 frame is open (C's order).
pub fn scope_or_frame_open() -> bool {
    scope_or_frame_open_c() != 0
}

/// The caller is the slots' frame thread (or a test's answer).
pub fn on_frame_thread() -> bool {
    on_frame_thread_c() != 0
}

/// Slot `k`'s scope entered (or a test's stand-in); false when refused.
pub fn scope_enter(k: u32) -> bool {
    scope_enter_c(k) != 0
}

/// A client's presentation scope is open (pres_open, interlocked).
pub fn present_open() -> bool {
    present_open_c() != 0
}

/// The probe's own canonical frame runs now (rid_probe_frame, interlocked).
pub fn probe_frame() -> bool {
    probe_frame_c() != 0
}

/// X4 puts the offer `id` into `player`'s memory and says so: whether it was new (or a test's stand-in).
pub fn add(player: Address, id: &u64) -> u8 {
    add_c(player, id)
}

/// A test takes the offers `ids` that are new to slot `k`'s player; false: there is no test.
pub fn tell_test(k: u32, ids: &[u64]) -> bool {
    tell_test_c(k, ids.as_ptr(), ids.len() as c_uint) != 0
}

/// ofd_find_out for C: 1 it was new, 0 it was not, -1 nobody was there to find it.
fn find_out_c(k: c_uint, id: u64) -> c_int {
    find_out(k, id).map_or(-1, flag)
}

/// ofd_entry for C: the entry as an address.
fn entry_c(entry: *mut c_void) -> u8 {
    dispatch(Address::new(entry as usize))
}

/// ofd_map_mission for C: the mission entry as an address (or null when hidden).
fn map_mission_c(entry: *mut c_void) -> *mut c_void {
    map_mission(Address::new(entry as usize)).as_c().cast()
}

x4::c_api! {
    module "players/missions/offer_discovery" prefix x4ofd;
    functions {
        #[hook] fn ofd_entry(entry: *mut c_void) -> u8 = entry_c(entry);
        #[hook] fn ofd_map_mission(entry: *mut c_void) -> *mut c_void = map_mission_c(entry);
        fn ofd_install() -> c_int = flag(install());
        fn ofd_restore() = restore();
        fn ofd_intact() -> c_int = flag(intact());
        fn ofd_pass(tick: u64) = pass(tick);
        fn ofd_find_out(k: c_uint, id: u64) -> c_int = find_out_c(k, id);
        fn ofd_pins() -> c_int = flag(pins());
        fn ofd_player() -> *mut u8 = player().as_c();
        fn ofd_status(out: *mut c_char, cap: usize) -> c_int = row_part(out, cap, status);
    }
    lua {
        lua_mpp_discovery = lua_export::mpp_discovery;
    }
    imports {
        fn page() -> *mut u8 = "ofd_page";
        fn page_set(page: *mut u8) = "(void)(ofd_page = page)";
        fn patched_get(out: *mut u8) = "(void)memcpy(out, ofd_patched, 5)";
        fn patched_set_c(bytes: *const u8) = "(void)memcpy(ofd_patched, bytes, 5)";
        fn map_patched_get(out: *mut u8) = "(void)memcpy(out, ofd_map_patched, OFD_MAP_PATCH)";
        fn map_patched_set_c(bytes: *const u8) = "(void)memcpy(ofd_map_patched, bytes, OFD_MAP_PATCH)";
        fn installed_c() -> c_int = "ofd_installed";
        fn installed_set_c(on: c_int) = "(void)(ofd_installed = on)";
        fn why() -> CText = "ofd_why";
        fn why_set(why: CText) = "(void)(ofd_why = why)";
        fn depth() -> c_int = "ofd_depth";
        fn depth_add(by: c_int) = "(void)(ofd_depth += by)";
        fn pass_thread_c() -> c_ulong = "ofd_thread";
        fn pass_thread_set_c(thread: c_ulong) = "(void)(ofd_thread = thread)";
        fn count_asked() = "(void)InterlockedIncrement64(&ofd_asked)";
        fn count_own() = "(void)InterlockedIncrement64(&ofd_own)";
        fn count_pass() = "(void)InterlockedIncrement64(&ofd_passes)";
        fn count_listed() = "(void)InterlockedIncrement64(&ofd_listed_count)";
        fn count_refused() = "(void)InterlockedIncrement64(&ofd_refused)";
        fn counters_clear() =
            "(void)(ofd_asked = ofd_own = ofd_passes = ofd_listed_count = ofd_refused = 0, ofd_depth = 0)";
        fn asked() -> i64 = "ofd_asked";
        fn own() -> i64 = "ofd_own";
        fn passes() -> i64 = "ofd_passes";
        fn listed_count() -> i64 = "ofd_listed_count";
        fn refused() -> i64 = "ofd_refused";
        fn original(entry: Address) -> u8 =
            "(ofd_original_test ? ofd_original_test : (ofd_fn)(void *)(ofd_page + OFD_TRAMPOLINE))(entry)";
        fn ancestor(entry: Address) -> u8 =
            "(ofd_ancestor_test ? ofd_ancestor_test : (ofd_fn)(void *)(X4P(OFD_ANCESTOR)))(entry)";
        fn seen(entry: Address) -> u8 = "(ofd_seen_test ? ofd_seen_test : (ofd_fn)(void *)(X4P(OFD_SEEN)))(entry)";
        fn add_c(player: Address, id: *const u64) -> u8 =
            "(ofd_add_test ? ofd_add_test : (ofd_add_fn)(void *)(X4P(OFD_ADD)))(player, id, 1)";
        fn teller_test() -> c_int = "ofd_teller_test";
        fn tell_test_c(k: c_uint, ids: *const u64, n: c_uint) -> c_int =
            "ofd_tell_test ? (ofd_tell_test(k, ids, n), 1) : 0";
        fn call_is_class(is_class: Address, place: Address, klass: c_uint) -> u8 =
            "((ofd_class_fn)(void *)is_class)(place, klass)";
        fn call_has(has: Address, memory: Address, id: u64) -> u8 = "((ofd_has_fn)(void *)has)(memory, id)";
        fn read_local_c(from: Address, to: *mut c_void, bytes: usize) -> c_int = "read_local(from, to, bytes)";
        fn entry_swap_c(expected: *const u8, value: *const u8) -> c_int =
            "view_cas_bytes(OFD_FN, expected, value, 5)";
        fn map_swap_c(expected: *const u8, value: *const u8) -> c_int =
            "view_cas_bytes(OFD_MAP_SITE, expected, value, OFD_MAP_PATCH)";
        fn image_loaded_c() -> c_int = "image != NULL";
        fn routine_pinned_c() -> c_int = "hash_ok(X4P(OFD_FN), OFD_FN_SIZE, OFD_FN_SHA)";
        fn ancestor_pinned_c() -> c_int = "hash_ok(X4P(OFD_ANCESTOR), OFD_ANCESTOR_SIZE, OFD_ANCESTOR_SHA)";
        fn seen_pinned_c() -> c_int = "hash_ok(X4P(OFD_SEEN), OFD_SEEN_SIZE, OFD_SEEN_SHA)";
        fn add_pinned_c() -> c_int = "hash_ok(X4P(OFD_ADD), OFD_ADD_SIZE, OFD_ADD_SHA)";
        fn map_loop_pinned_c() -> c_int = "hash_ok(X4P(OFD_MAP_LOOP), OFD_MAP_LOOP_SIZE, OFD_MAP_LOOP_SHA)";
        fn owner_test_set_c() -> c_int = "ofd_owner_test != NULL";
        fn owner_test(id: u64) -> c_uint = "ofd_owner_test(id)";
        fn owners_counted_c() -> c_int = "mpp_count || mpp_first_count";
        fn slot_of_cue(id: u64) -> c_uint = "mpp_slot_of(uimis_cue(id))";
        fn offers_at() -> c_uint = "UIMIS_OFFERS";
        fn offer_size() -> c_uint = "UIMIS_OFFER_SIZE";
        fn missions_armed_c() -> c_int = "mpp_armed";
        fn issued() -> u64 = "stats.issued";
        fn scope_or_frame_open_c() -> c_int = "pstk_scope_slot || mpp_active_open || pres_open || mpp_a1_open";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn present_open_c() -> c_int = "InterlockedCompareExchange(&pres_open, 0, 0) != 0";
        fn present_slot() -> c_uint = "(unsigned)pres_slot";
        fn local_slot() -> c_uint = "(unsigned)stats.slot";
        fn probe_frame_c() -> c_int = "InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0";
        fn on_frame_thread_c() -> c_int = "ofd_frame_test >= 0 ? ofd_frame_test : pslot_frame_thread()";
        fn manager() -> Address = "uimis_manager(UIMIS_MISSION_MANAGER)";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn scope_enter_c(k: c_uint) -> c_int = "ofd_scope_test ? ofd_scope_test(k, 1) : pslot_enter(k)";
        fn scope_leave(k: c_uint) = "ofd_scope_test ? (void)ofd_scope_test(k, 0) : (void)pslot_leave(k)";
    }
    constants {
        OFD_FN = ROUTINE;
        OFD_UNIVERSE = UNIVERSE;
        OFD_PLAYER = PLAYER;
        OFD_MEMORY = MEMORY;
        OFD_MEMORY_HAS = MEMORY_HAS;
        OFD_IS_CLASS = IS_CLASS;
        OFD_PLACE_CLASS = PLACE_CLASS;
        OFD_FLAG = FLAG;
        OFD_ENTRY_VALID = ENTRY_VALID;
        OFD_ENTRY_PLACE = ENTRY_PLACE;
        OFD_HEAD = HEAD;
        OFD_STUB = STUB;
        OFD_TRAMPOLINE = TRAMPOLINE;
        OFD_MAP_SITE = MAP_SITE;
        OFD_MAP_PATCH = MAP_PATCH;
        OFD_MAP_STUB = MAP_STUB;
        OFD_MAP_STUB_SIZE = MAP_STUB_SIZE;
        OFD_OFFERS_MAX = OFFERS_MAX;
        OFD_PERIOD = PERIOD;
        OFD_PHASE = PHASE;
    }
}
