//! What the C unit sees of pilot collect while C code still reads it (tools/dev/rust_shell.py): the touch
//! wrappers and the sound the kept C part puts into X4 (by these C names), the slot test, the row; the kept C
//! part's state (arming, pkup_why, X4's functions in pkup_fn, the kinds table) and the neighbours' C it reads and
//! calls (pilot_slots, pilot_stock, pilot_present, pilot_native, local_audio, the stats).
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, data};

use super::sound_play::{self, SoundRest};
use super::state::STATE;
use super::status_write;
use super::touch_apply;
use super::toucher_find;
use super::types::{
    DEPTH, KIND_LEARN, KIND_NAV, KIND_PROBE, KIND_SAT, KIND_TOWER, KIND_WARES, KINDS, TouchRest,
};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// pkup_on: the touch rule is on.
pub fn on() -> bool {
    on_c() != 0
}

/// pkup_fn.occupied is set.
pub fn occupied_set() -> bool {
    occupied_set_c() != 0
}

/// pkup_fn.ship_data is set.
pub fn ship_data_set() -> bool {
    ship_data_set_c() != 0
}

/// pilot_present's scope is open (InterlockedCompareExchange(&pres_open, 0, 0)).
pub fn present_open() -> bool {
    present_open_c() != 0
}

/// Slot k's record says seated.
pub fn slot_seated(k: u32) -> bool {
    slot_seated_c(k) != 0
}

/// Slot k is on foot.
pub fn slot_walking(k: u32) -> bool {
    slot_walking_c(k) != 0
}

/// The kind's table row says: only a touched ship of the deployable kind.
pub fn kind_ship(kind: u32) -> bool {
    kind_ship_c(kind) != 0
}

/// native_gate_local_audio is on.
pub fn local_audio_on() -> bool {
    local_audio_on_c() != 0
}

/// The session is active (stats.active).
pub fn stats_active() -> bool {
    stats_active_c() != 0
}

/// X4's sound start through pkup_fn.sound (C calls it unchecked).
pub fn sound_call(manager: Address, id: Address, emitter: Address, rest: [u64; 12]) -> u64 {
    let [a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15] = rest;
    sound_call_c(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15)
}

/// A touch wrapper's body: the kind and the arguments as X4 passed them.
fn touch_of(
    kind: u32,
    object: *mut c_void,
    other: *mut c_void,
    time: f64,
    toucher: *mut c_void,
    rest: [u64; 8],
) {
    touch_apply::touch(kind, at(object), at(other), time, at(toucher), TouchRest(rest));
}

x4::c_api! {
    module "players/slots/pilot_collect" prefix x4pkup;
    state {
        pkup_scoped: [Volatile<i64>; 6] = STATE.counts.scoped;
        pkup_refused: Volatile<i64> = STATE.counts.refused;
        pkup_played: Volatile<i64> = STATE.counts.played;
        pkup_dropped: Volatile<i64> = STATE.counts.dropped;
        pkup_touch_test: Option<extern "C" fn(*mut c_void, *mut c_void, f64, *mut c_void, u64, u64, u64, u64, u64,
            u64, u64, u64)> = STATE.tests.touch;
        pkup_enter_test: Option<extern "C" fn(c_uint) -> c_int> = STATE.tests.enter;
        pkup_leave_test: Option<extern "C" fn(c_uint)> = STATE.tests.leave;
    }
    functions {
        fn pkup_slot_of(kind: c_uint, object: *const u8, other: *const u8, toucher: *const u8) -> c_uint =
            toucher_find::slot_of(kind, at(object), at(other), at(toucher));
        fn pkup_touch_nav(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64, a6: u64,
            a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_NAV, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_touch_probe(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64,
            a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_PROBE, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_touch_sat(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64, a6: u64,
            a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_SAT, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_touch_tower(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64,
            a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_TOWER, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_touch_wares(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64,
            a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_WARES, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_touch_learn(object: *mut c_void, other: *mut c_void, time: f64, toucher: *mut c_void, a5: u64,
            a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) =
            touch_of(KIND_LEARN, object, other, time, toucher, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn pkup_sound(manager: *mut c_void, id: *mut c_void, emitter: *mut c_void, a4: u64, a5: u64, a6: u64,
            a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64, a13: u64, a14: u64, a15: u64) -> u64 =
            sound_play::sound(at(manager), at(id), at(emitter),
                SoundRest([a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15]));
        fn pkup_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    imports {
        fn on_c() -> c_int = "pkup_on";
        fn installed() -> c_int = "pkup_installed";
        fn why() -> CText = "pkup_why";
        fn image_base() -> Address = "pnat_base";
        fn kind_target(kind: c_uint) -> c_uint = "pkup_kinds[kind].target";
        fn kind_ship_c(kind: c_uint) -> c_int = "pkup_kinds[kind].ship";
        fn occupied_set_c() -> c_int = "pkup_fn.occupied != NULL";
        fn occupied_of(player: Address) -> Address =
            "({ void *occupied_ = NULL; pkup_fn.occupied(player, &occupied_); (unsigned char *)occupied_; })";
        fn ship_data_set_c() -> c_int = "pkup_fn.ship_data != NULL";
        fn ship_data(macro_: Address) -> Address = "(unsigned char *)pkup_fn.ship_data(macro_)";
        fn sound_call_c(manager: Address, id: Address, emitter: Address, a4: u64, a5: u64, a6: u64, a7: u64, a8: u64,
            a9: u64, a10: u64, a11: u64, a12: u64, a13: u64, a14: u64, a15: u64) -> u64 =
            "pkup_fn.sound(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn present_open_c() -> c_int = "InterlockedCompareExchange(&pres_open, 0, 0) != 0";
        fn player1() -> Address = "pslot_p1";
        fn slot_seated_c(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_walking_c(k: c_uint) -> c_int = "pslots[k].walking != 0";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn company_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn company_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn local_audio_on_c() -> c_int = "laud_on != 0";
        fn stats_active_c() -> c_int = "stats.active != 0";
        fn stats_slot() -> c_uint = "stats.slot";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PKUP_NAV = KIND_NAV;
        PKUP_PROBE = KIND_PROBE;
        PKUP_SAT = KIND_SAT;
        PKUP_TOWER = KIND_TOWER;
        PKUP_WARES = KIND_WARES;
        PKUP_LEARN = KIND_LEARN;
        PKUP_KINDS = KINDS;
        PKUP_DEPTH = DEPTH;
        PKUP_PARENT = data::component::PARENT.offset;
        PKUP_MACRO = data::component::MACRO;
        PKUP_SHIP_KIND = data::ship_macro_data::proposed::KIND;
        PKUP_SHIP_DEPLOYABLE = data::ship_macro_data::proposed::KIND_DEPLOYABLE;
        PKUP_FLAG = data::deployable::proposed::NO_TAKE_FLAG;
        PKUP_OWNER = data::component::slot::OWNER.offset();
        PKUP_PLAYER_FACTION = data::faction::global::PLAYER_FACTION.rva;
    }
    c_includes {
        "players/slots/pilot_collect/c_shared_fn.h";
        "players/slots/pilot_collect/c_kept_touches.h";
        "players/slots/pilot_collect/c_kept.h";
    }
}
