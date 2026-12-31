//! What the C unit sees of pilot transit while C code still reads it (tools/dev/rust_shell.py): the note X4
//! reaches through the trampoline (by its C name), the scope pass, the reset, the row; the kept C part's state
//! (ptran_on, ptran_installed, ptran_why, ptran_fn) and the neighbours' C it reads and calls (pilot_present's
//! scope and RNG hold, pilot_slots).
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, data};

use super::state::{self, STATE};
use super::{effect_apply, lua_export, pass_note, status_write};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// The trampoline's target (ptran_gate_test): X4's answer through ptran_fn.player_ship (C calls it unchecked),
/// then the note.
fn gate_test(unused: *mut c_void, out: *mut *mut c_void, ship: *mut u8) -> *mut *mut c_void {
    let answer = player_ship_call(at(unused), at(out));
    pass_note::note(at(ship));
    answer.as_c().cast()
}

/// ptran_installed.
pub fn installed() -> bool {
    installed_c() != 0
}

/// pilot_present's scope is open (InterlockedCompareExchange(&pres_open, 0, 0)).
pub fn present_open() -> bool {
    present_open_c() != 0
}

/// Slot k's record says seated.
pub fn slot_seated(k: u32) -> bool {
    slot_seated_c(k) != 0
}

/// X4's camera is in an external view (ptran_fn.external, C calls it unchecked).
pub fn external_view() -> bool {
    external_c() != 0
}

/// `body` with pilot_present's RNG word held (pres_rng_hold before, pres_rng_back after, as C's around its
/// __try).
pub fn with_rng_held<R>(body: impl FnOnce() -> R) -> R {
    let mut word = 0u64;
    let rng = rng_hold(&mut word);
    let result = body();
    rng_back(rng, word);
    result
}

x4::c_api! {
    module "players/slots/pilot_transit" prefix x4ptran;
    state {
        ptran_pending: Volatile<i64> = STATE.pending;
        ptran_notes: Volatile<i64> = STATE.notes;
        ptran_passes: Volatile<i64> = STATE.passes;
        ptran_effects: Volatile<i64> = STATE.effects;
        ptran_external: Volatile<i64> = STATE.external;
        ptran_other: Volatile<i64> = STATE.other;
        ptran_faults: Volatile<i64> = STATE.faults;
    }
    functions {
        fn ptran_gate_test(unused: *mut c_void, out: *mut *mut c_void, ship: *mut u8) -> *mut *mut c_void =
            gate_test(unused, out, ship);
        fn ptran_scope_pass() = effect_apply::scope_pass();
        fn ptran_reset() = state::reset();
        fn ptran_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_pilot_present_transit = lua_export::pilot_present_transit;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn present_armed() -> c_int = "pres_armed";
        fn asked() -> c_int = "ptran_asked";
        fn set_asked(on: c_int) = "(void)(ptran_asked = on)";
        fn set_on(on: c_int) = "(void)(ptran_on = on)";
        fn stats_slot() -> c_uint = "stats.slot";
        fn pins() -> c_int = "ptran_pins()";
        fn on() -> c_int = "ptran_on";
        fn installed_c() -> c_int = "ptran_installed";
        fn set_why_none() = "(void)(ptran_why = \"-\")";
        fn set_why_gate_fault() = "(void)(ptran_why = \"gate_fault\")";
        fn uninstall() = "ptran_uninstall()";
        fn present_slot() -> c_uint = "pres_slot";
        fn present_open_c() -> c_int = "InterlockedCompareExchange(&pres_open, 0, 0) != 0";
        fn slot_seated_c(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn player_ship_call(unused: Address, out: Address) -> Address =
            "(unsigned char *)ptran_fn.player_ship(unused, (void **)out)";
        fn player_ship_out() -> Address =
            "({ void *ship_ = NULL; ptran_fn.player_ship(NULL, &ship_); (unsigned char *)ship_; })";
        fn external_c() -> c_int = "ptran_fn.external() != 0";
        fn controlled_of(player: Address) -> Address =
            "({ void *controlled_ = NULL; ptran_fn.controlled(player, &controlled_); (unsigned char *)controlled_; })";
        fn cockpit_of(controlled: Address) -> Address =
            "({ void *cockpit_ = NULL; ptran_fn.cockpit(controlled, &cockpit_); (unsigned char *)cockpit_; })";
        fn gate_effect(cockpit: Address) = "ptran_fn.fx(cockpit)";
        fn universe_at() -> Address = "ptran_fn.universe_at";
        fn rng_hold(word: *mut u64) -> *mut u64 = "pres_rng_hold(word)";
        fn rng_back(rng: *mut u64, word: u64) = "pres_rng_back(rng, word)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PTRAN_PLAYER = data::universe::PLAYER.offset;
    }
    c_includes {
        "players/slots/pilot_transit/c_shared_fn.h";
        "players/slots/pilot_transit/c_kept_field.h";
        "players/slots/pilot_transit/c_kept_pins.h";
        "players/slots/pilot_transit/c_kept.h";
    }
}
