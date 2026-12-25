//! What the C unit sees of pilot room attention while C code still reads it (tools/dev/rust_shell.py): the hook
//! the kept C part swaps into the room classes' slot 703 (by its C name), the holder, the slots' pass, the reset,
//! the row part; the kept C part's state (prat_on, prat_installed, prat_why, prat_failed_rva) and the room vtable
//! table, the neighbours' C it reads (pilot_slots, the stats).
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, Row, data};

use super::state::{self, STATE};
use super::{holder_find, lua_export, player_raise, room_raise, status_write, x4_needs};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;
/// The hooked room classes (PRAT_VTABLES: U::Room, U::Cockpit, U::ControlRoom, U::DockingBay).
pub const VTABLES: usize = 4;
/// The landing pad's place among them (PRAT_BAY).
pub const BAY: u32 = 3;
/// X4's room compute (slot 703): the room's attention level (C's prat_compute_fn).
pub type ComputeFn = extern "C" fn(*mut c_void) -> i32;
/// X4's SetAttention(component, level) (C's prat_set_fn).
pub type SetFn = extern "C" fn(*mut c_void, c_int);

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// prat_status(out, capacity, n): the part after n bytes; the new length, 0 when it does not fit; n while the
/// option is off.
fn status(out: *mut c_char, capacity: usize, n: c_int) -> c_int {
    if n <= 0 || n as usize >= capacity {
        return 0;
    }
    if on() == 0 && installed_c() == 0 {
        return n;
    }
    let mut row = Row::begin_c(out.wrapping_add(n as usize), capacity - n as usize);
    status_write::part(&mut row);
    if row.fits() { n + row.len() as c_int } else { 0 }
}

/// Append the seated player readings only when the switch is enabled.
fn player_status(out: *mut c_char, capacity: usize, n: c_int) -> c_int {
    if n <= 0 || n as usize >= capacity {
        return 0;
    }
    if STATE.player_on.get() == 0 {
        return n;
    }
    let mut row = Row::begin_c(out.wrapping_add(n as usize), capacity - n as usize);
    status_write::players(&mut row);
    if row.fits() { n + row.len() as c_int } else { 0 }
}

/// prat_installed.
pub fn installed() -> bool {
    installed_c() != 0
}

/// Slot k's record says seated.
pub fn slot_seated(k: u32) -> bool {
    slot_seated_c(k) != 0
}

/// prat_arm_check(image, &rva): the pins on the live image; the failed RVA when they do not hold.
pub fn arm_check() -> (bool, u32) {
    let mut failed_rva: c_uint = 0;
    let armed = arm_check_c(&mut failed_rva) != 0;
    (armed, failed_rva)
}

/// Someone sits at slot k in this tick (pilot_slot_someone(k, stats.issued)).
pub fn slot_someone(k: u32) -> bool {
    slot_someone_c(k) != 0
}

x4::c_api! {
    module "players/slots/pilot_room_attention" prefix x4prat;
    state {
        prat_compute_override: Option<extern "C" fn(*mut c_void) -> i32> = STATE.compute_override;
        prat_set_override: Option<extern "C" fn(*mut c_void, c_int)> = STATE.set_override;
        prat_asked: Volatile<i64> = STATE.asked;
        prat_raised: Volatile<i64> = STATE.raised;
        prat_raised_first: Volatile<i64> = STATE.raised_first;
        prat_raised_bays: Volatile<i64> = STATE.raised_bays;
        prat_recomputed: Volatile<i64> = STATE.recomputed;
        ppat_on: c_int = STATE.player_on;
        ppat_checks: Volatile<i64> = STATE.checks;
        ppat_runs: Volatile<i64> = STATE.runs;
        ppat_children: Volatile<i64> = STATE.children;
        ppat_still: Volatile<i64> = STATE.still;
        ppat_refused: Volatile<i64> = STATE.refused;
        ppat_notlive: Volatile<i64> = STATE.notlive;
        ppat_faults: Volatile<i64> = STATE.faults;
        ppat_got: [c_int; 9] = STATE.got;
        ppat_cgot: [c_int; 9] = STATE.cgot;
        ppat_seen_mask: c_uint = STATE.seen_mask;
        ppat_seen: [[c_int; 5]; 9] = STATE.seen;
        ppat_enter_override: Option<extern "C" fn(c_uint) -> c_int> = STATE.enter_override;
        ppat_leave_override: Option<extern "C" fn(c_uint) -> c_int> = STATE.leave_override;
        ppat_own_override: Option<extern "C" fn(*mut c_void) -> u8> = STATE.own_override;
    }
    functions {
        fn prat_holder(room: *const u8) -> c_uint = holder_find::holder(at(room));
        fn prat_room_attention(room: *mut c_void) -> i32 = room_raise::room_attention(at(room));
        fn prat_pass() = room_raise::pass();
        fn prat_reset() = state::reset();
        fn ppat_reset() = state::player_reset();
        fn ppat_pass() = player_raise::pass();
        fn ppat_level(component: *const u8) -> c_int = player_raise::level(at(component));
        fn ppat_status(out: *mut c_char, capacity: usize, n: c_int) -> c_int = player_status(out, capacity, n);
        fn prat_status(out: *mut c_char, capacity: usize, n: c_int) -> c_int = status(out, capacity, n);
    }
    lua {
        lua_pilot_slots_player_attention = lua_export::pilot_slots_player_attention;
        lua_pilot_slots_room_attention = lua_export::pilot_slots_room_attention;
    }
    imports {
        fn computer_of(player: Address) -> Address = "pvehk_computer_of(player)";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn on() -> c_int = "prat_on";
        fn first() -> c_int = "prat_first";
        fn set_first(on: c_int) = "(void)(prat_first = on)";
        fn player_one() -> Address = "pslot_p1";
        fn swapped() -> c_int = "InterlockedCompareExchange(&pres_parent_swapped, 0, 0)";
        fn saved_parent() -> Address = "pres_parent_saved";
        fn set_on(on: c_int) = "(void)(prat_on = on)";
        fn arm_check_c(failed_rva: *mut c_uint) -> c_int = "prat_arm_check(image, failed_rva)";
        fn issued_tick() -> u64 = "stats.issued";
        fn installed_c() -> c_int = "prat_installed";
        fn why() -> CText = "prat_why";
        fn failed_rva() -> c_uint = "prat_failed_rva";
        fn image_base() -> Address = "pnat_base";
        fn vtable_rva(i: c_uint) -> c_uint = "prat_vtables[i]";
        fn slot_seated_c(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_someone_c(k: c_uint) -> c_int = "pilot_slot_someone(k, stats.issued) != 0";
    }
    constants {
        PPAT_OWN = x4_needs::OWN;
        PPAT_STACK = x4_needs::STACK;
        PPAT_STACK_TOP = data::ai_call_stack_context::OWNER;
        PPAT_CONTEXT_LEVEL = x4_needs::CONTEXT_LEVEL;
        PPAT_CONTEXT_WAKE = data::ai_script_context::WAKE_MASK;
        PILOT_SLOTS = PLAYER_SLOTS;
        PRAT_VTABLES = VTABLES;
        PRAT_BAY = BAY;
        PRAT_DEPTH = holder_find::DEPTH;
        PRAT_INROOM = data::attention_level::proposed::INROOM;
        PRAT_ATTENTION = data::component::ATTENTION.offset;
        PRAT_LIVE = data::component::IN_UNIVERSE.offset;
        PRAT_PARENT = data::component::PARENT.offset;
        PRAT_ROOM_COMPUTE = data::room::function::COMPUTE_ATTENTION.rva;
        PRAT_SET_ATTENTION = data::component::function::SET_ATTENTION.rva;
    }
    c_includes {
        "players/slots/pilot_room_attention/c_kept_entry.h";
        "players/slots/pilot_room_attention/c_kept.h";
    }
}
