//! What the C unit sees of pilot fire (tools/dev/rust_shell.py): the state under its C names (pilot_aim,
//! pilot_attack, pilot_death, pilot_join_modules, pilot_aim_present, hit_native, the gate and the tests read it);
//! the step, the receipt, the rows, arming, the stop and the lookups under their C names; the X4 calls (start
//! and stop shooting, the magazine refill, <shoot_at>); the kept C part's pins, and the neighbours' C it reads
//! (pilot_inputs' slots and window, pilot_stock, pilot_native, ui_replay, pilot_aim, pilot_attack,
//! scan_long, world_identity, the gate's counters).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::data::{
    defensible, mindless_shoot_controller, missile_launcher, player, player_bomb_launcher_shoot_controller,
    player_shoot_controller, ship, weapon,
};
use x4::{Address, CText, Row, registry};

use super::controller_resolve::replaced;
use super::object_find::{find, is_class, under};
use super::state::STATE;
use super::triggers_write::{end, restore};
use super::types::{
    AHEAD, AT_TARGET, DOMAIN, FireSlot, GUNS, Gun, MissileSlot, PRIMARY, SCANNING, SECONDARY, SecondCounts,
    WhyEntry, Yields, mode,
};
use super::{fire_arm, frame_apply, guns_read, missiles_apply, receipt_write, status_write, trigger_compute};

/// pilot_inputs' PILOT_SLOTS: player slots 1..N.
pub const PILOT_SLOTS: usize = 8;
/// In place of X4's runtime-ID lookup (tests' pfire_find_override; pilot_inputs' pilot_find_fn).
pub type FindFn = extern "C" fn(*mut c_void, u64, c_uint) -> *mut c_void;
/// X4's <shoot_at> controller installer, or the tests' stand-in (pfire_shoot_at_fn).
pub type ShootAtFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u8, f32, u8);
/// X4's start and stop of a weapon's shooting (pfire_shoot_fn).
type ShootFn = extern "C" fn(*mut c_void) -> u8;
/// X4's lazy magazine refill: gun, now (pfire_reload_fn).
type RefillFn = extern "C" fn(*mut c_void, f64) -> u8;

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// C's int truth.
fn is(value: c_int) -> bool {
    value != 0
}

/// The tests' lookup of a runtime ID (C passes no map and the component mode).
pub fn call_find_test(test: FindFn, runtime: u64) -> Address {
    at(test(core::ptr::null_mut(), runtime, registry::FIND_MODE_COMPONENT))
}

/// X4 installs a Mindless controller on the weapon (or keeps its own) and posts the shoot events.
pub fn start_shooting(gun: Address) {
    weapon::proposed::function::START_SHOOTING.as_c_fn::<ShootFn>()(gun.as_c().cast::<c_void>());
}

/// X4 deletes the weapon's shoot controller.
pub fn stop_shooting(gun: Address) {
    weapon::proposed::function::STOP_SHOOTING.as_c_fn::<ShootFn>()(gun.as_c().cast::<c_void>());
}

/// X4's lazy refill of the weapon's magazine at game time `now`.
pub fn refill_magazine(gun: Address, now: f64) {
    weapon::proposed::function::REFILL_MAGAZINE.as_c_fn::<RefillFn>()(gun.as_c().cast::<c_void>(), now);
}

/// <shoot_at>'s controller for one launcher at one target, no further targets (the tests' stand-in when set).
pub fn shoot_at(launcher: Address, target: Address) {
    let shoot_at = STATE
        .tests
        .shoot_at
        .get()
        .unwrap_or_else(|| weapon::proposed::function::SHOOT_AT.as_c_fn::<ShootAtFn>());
    let mut list = [0u64; 3];
    shoot_at(
        launcher.as_c().cast::<c_void>(),
        target.as_c().cast::<c_void>(),
        list.as_mut_ptr().cast::<c_void>(),
        0,
        0.0,
        0,
    );
}

/// The frame's game time into `now` (pfire_now: pilot_native's reader or the tests'); false when unreadable.
pub fn now_into(now: &mut f64) -> bool {
    is(now_into_c(now))
}

/// The session runs (stats.active).
pub fn session_active() -> bool {
    is(session_active_c())
}

/// pilot_inputs is armed.
pub fn pilots_armed() -> bool {
    is(pilots_armed_c())
}

/// The world identities are installed.
pub fn world_identity_installed() -> bool {
    is(world_identity_installed_c())
}

/// The pins hold (the kept C part: checked once).
pub fn pins() -> bool {
    is(pins_c())
}

/// pilot_attack armed (slot k's shots are its player's).
pub fn attack_arm() -> bool {
    is(attack_arm_c())
}

/// pilot_attack's status row into `rest`; its length, 0 when it does not fit.
pub fn attack_status(rest: &mut [u8]) -> c_int {
    attack_status_c(rest.as_mut_ptr().cast::<c_char>(), rest.len())
}

/// The slot record's resolved flag.
pub fn slot_resolved(s: Address) -> bool {
    is(slot_resolved_c(s))
}

/// Slot `k` (2..N, 1-based) sits at the controls of `ship` now.
pub fn at_helm(k: c_uint, ship: Address) -> bool {
    is(at_helm_c(k, ship))
}

/// The player of slot `slot` (1-based) has left the controls of the ship it flew last: on foot, or at another post
/// (pfire_left_controls).
pub fn left_controls(slot: c_uint) -> bool {
    is(left_controls_c(slot))
}

/// The ship slot `slot` (1-based) flew last is another player's company's now, and they sit at no post in it.
pub fn ship_given(slot: c_uint, ship: Address) -> bool {
    is(ship_given_c(slot, ship))
}

/// The slot is the local player's.
pub fn slot_player(s: Address) -> bool {
    is(slot_player_c(s))
}

/// The slot is driven by its record.
pub fn slot_driving(s: Address) -> bool {
    is(slot_driving_c(s))
}

/// The slot's record holds the primary trigger.
pub fn slot_fire_button(s: Address) -> bool {
    is(slot_fire_button_c(s))
}

/// The slot's record is in travel mode.
pub fn slot_travel(s: Address) -> bool {
    is(slot_travel_c(s))
}

/// Slot `slot` (1-based) is absent at `tick` (hot join: no record yet).
pub fn slot_silent(slot: c_uint, tick: u64) -> bool {
    is(slot_silent_c(slot, tick))
}

/// Slot `slot` (1-based) takes part at `tick`.
pub fn slot_enrolled(slot: c_uint, tick: u64) -> bool {
    is(slot_enrolled_c(slot, tick))
}

/// Slot `slot` (1-based) is flown through the stock path.
pub fn stock_slot(slot: c_uint) -> bool {
    is(stock_slot_c(slot))
}

/// Slot `i`'s (0-based) captured primary trigger.
pub fn stock_fire_on(i: c_uint) -> bool {
    is(stock_fire_on_c(i))
}

/// Slot `i`'s (0-based) captured secondary trigger.
pub fn stock_fire2_on(i: c_uint) -> bool {
    is(stock_fire2_on_c(i))
}

/// Slot `slot` (1-based) is in the long-range scan mode.
pub fn scan_long_on(slot: c_uint) -> bool {
    is(scan_long_on_c(slot))
}

/// The launcher's missile is not guided (X4's own answer, c_shared.h).
pub fn unguided(launcher: Address) -> bool {
    is(unguided_c(launcher))
}

/// The UI replay's missile family is on.
pub fn replay_missiles() -> bool {
    is(replay_missiles_c())
}

/// The UI replay's weapon family is on.
pub fn replay_weapons() -> bool {
    is(replay_weapons_c())
}

/// pfire_status: the row, or 0 when pilot attack's part does not fit.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    if status_write::status(&mut row) { row.end() } else { 0 }
}

/// pfire_frame_text: the receipt, or 0 when a gun could not be read or the text does not fit.
fn frame_text_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    if receipt_write::frame_text(&mut row) { row.end() } else { 0 }
}

/// pfire_guns_text: the text starts empty (C's out[0] = 0); the length of the guns that fit.
fn guns_text_c(out: *mut c_char, capacity: usize) -> c_int {
    *slice_mut(out, 1).first_mut().expect("pfire_guns_text: NULL out") = 0;
    let mut row = Row::begin_c(out, capacity);
    receipt_write::guns_text(&mut row);
    row.len() as c_int
}

/// The pilot_slot a C caller passed.
fn slot_record(s: *const PilotSlot) -> Address {
    at(s)
}

x4::c_api! {
    module "players/slots/pilot_fire" prefix x4pfire;
    state {
        pfire_slots: [FireSlot; PILOT_SLOTS] = STATE.slots;
        pfire_missiles: [MissileSlot; PILOT_SLOTS] = STATE.missiles;
        pfire_why: [WhyEntry; PILOT_SLOTS] = STATE.why;
        pfire_second: [SecondCounts; PILOT_SLOTS] = STATE.second;
        pfire_both_on: c_int = STATE.both_on;
        pfire_mode: c_int = STATE.mode;
        pfire_pins_checked: c_int = STATE.pins_checked;
        pfire_released: c_int = STATE.released;
        pfire_script_mask: c_uint = STATE.script_mask;
        pfire_stock_mask: c_uint = STATE.stock_mask;
        pfire_reload_skips: u64 = STATE.counts.reload_skips;
        pfire_filled: u64 = STATE.counts.filled;
        pfire_filled_tick: u64 = STATE.counts.filled_tick;
        pfire_missile_starts: u64 = STATE.counts.missile_starts;
        pfire_missile_stops: u64 = STATE.counts.missile_stops;
        pfire_missile_empty: u64 = STATE.counts.missile_empty;
        pfire_missile_no_target: u64 = STATE.counts.missile_no_target;
        pfire_frames: u64 = STATE.counts.frames;
        pfire_tick: u64 = STATE.counts.tick;
        pfire_triggered: u64 = STATE.counts.triggered;
        pfire_lease_waits: u64 = STATE.counts.lease_waits;
        pfire_installs: u64 = STATE.counts.installs;
        pfire_replaced_at_lease: u64 = STATE.counts.replaced_at_lease;
        pfire_cleared: u64 = STATE.counts.cleared;
        pfire_receipt_tick: u64 = STATE.counts.receipt_tick;
        pfire_receipt: u64 = STATE.counts.receipt;
        pfire_replaced_by_sim: u64 = STATE.counts.replaced_by_sim;
        pfire_retaken: u64 = STATE.counts.retaken;
        pfire_retake_waits: u64 = STATE.counts.retake_waits;
        pfire_trigger_restored: u64 = STATE.counts.trigger_restored;
        pfire_guns_lost: u64 = STATE.counts.guns_lost;
        pfire_let_go: u64 = STATE.counts.let_go;
        pfire_relets: u64 = STATE.counts.relets;
        pfire_follow_taken: u64 = STATE.counts.follow_taken;
        pfire_follow_left: u64 = STATE.counts.follow_left;
        pfire_yielded: Yields = STATE.counts.yielded;
        pfire_last_tick: u64 = STATE.last.tick;
        pfire_last_slot: c_uint = STATE.last.slot;
        pfire_last_gun: c_uint = STATE.last.gun;
        pfire_last_local: c_int = STATE.last.local;
        pfire_last_class: CText = STATE.last.class;
        pfire_frame_firing: c_uint = STATE.frame_firing;
        pfire_failures: Volatile<i64> = STATE.failures;
        pfire_stage: CText = STATE.stage;
        pfire_find_override: Option<extern "C" fn(*mut c_void, u64, c_uint) -> *mut c_void> = STATE.tests.find;
        pfire_shoot_at_override: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u8, f32, u8)> =
            STATE.tests.shoot_at;
    }
    functions {
        fn pfire_find(runtime: u64) -> *mut c_void = find(runtime).as_c().cast::<c_void>();
        fn pfire_is(object: *const u8, vtable_rva: c_uint) -> c_int = c_int::from(is_class(at(object), vtable_rva));
        fn pfire_under(component: *mut u8, ship: *const u8) -> c_int = c_int::from(under(at(component), at(ship)));
        fn pfire_look(slot: c_uint, ship: *mut u8) = guns_read::look(slot, at(ship));
        fn pfire_replaced(s: *const PilotSlot, g: *mut Gun, slot: c_uint, index: c_uint, controller: *mut u8,
                          take: c_int) -> c_int =
            replaced(slot_record(s), refer(g).expect("pfire_replaced: NULL gun"), slot, index, at(controller),
                     is(take)).code();
        fn pfire_end(s: *const PilotSlot, f: *mut FireSlot, slot: c_uint) -> c_int =
            c_int::from(end(slot_record(s), refer(f).expect("pfire_end: NULL lease"), slot));
        fn pfire_slot_target(slot: c_uint) -> u64 = missiles_apply::slot_target(slot);
        fn pfire_wanted(s: *const PilotSlot, slot: c_uint, tick: u64) -> u8 =
            trigger_compute::wanted(slot_record(s), slot, tick);
        fn pfire_before_release() -> c_int = c_int::from(frame_apply::before_release());
        fn pfire_frame_text(out: *mut c_char, capacity: usize) -> c_int = frame_text_c(out, capacity);
        fn pfire_guns_text(out: *mut c_char, capacity: usize) -> c_int = guns_text_c(out, capacity);
        fn pfire_restore() = restore();
        fn pfire_check() -> c_int = c_int::from(fire_arm::check());
        fn pfire_arm(wanted: c_int) -> c_int = c_int::from(fire_arm::arm(wanted));
        fn pfire_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
    }
    imports {
        fn armed() -> c_int = "pfire_armed";
        fn set_armed(on: c_int) = "(void)(pfire_armed = on)";
        fn issued() -> u64 = "stats.issued";
        fn session_active_c() -> c_int = "stats.active != 0";
        fn pilots_armed_c() -> c_int = "pilot_armed != 0";
        fn ui_thread() -> c_uint = "ui_thread";
        fn world_identity_installed_c() -> c_int = "world_identity_installed != 0";
        fn pins_c() -> c_int = "pfire_pins()";
        fn attack_arm_c() -> c_int = "patk_arm()";
        fn attack_status_c(out: *mut c_char, capacity: usize) -> c_int = "patk_status(out, capacity)";
        fn now_into_c(now: &mut f64) -> c_int = "pfire_now(now)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn pilot_frame_tick() -> u64 = "pilot_frame_tick";
        fn slot_at(i: c_uint) -> Address = "(unsigned char *)&pilot_slots[i]";
        fn slot_object(s: Address) -> Address = "((const pilot_slot *)s)->object";
        fn slot_resolved_c(s: Address) -> c_int = "((const pilot_slot *)s)->resolved != 0";
        fn slot_player_c(s: Address) -> c_int = "((const pilot_slot *)s)->player != 0";
        fn slot_driving_c(s: Address) -> c_int = "((const pilot_slot *)s)->driving != 0";
        fn slot_fire_button_c(s: Address) -> c_int = "(((const pilot_slot *)s)->record.buttons & 1) != 0";
        fn slot_travel_c(s: Address) -> c_int = "(((const pilot_slot *)s)->record.mode & PILOT_MODE_TRAVEL) != 0";
        fn at_helm_c(k: c_uint, ship: Address) -> c_int = "pslot_at_helm(k, ship)";
        fn left_controls_c(slot: c_uint) -> c_int = "pfire_left_controls(slot)";
        fn ship_given_c(slot: c_uint, ship: Address) -> c_int = "uitrade_ship_given(slot, ship)";
        fn slot_saved(i: c_uint) -> u64 = "pilot_slots[i].saved";
        fn slot_silent_c(slot: c_uint, tick: u64) -> c_int = "pilot_slot_silent(slot, tick, pilot_delay)";
        fn slot_enrolled_c(slot: c_uint, tick: u64) -> c_int = "pilot_slot_enrolled(slot, tick)";
        fn stock_slot_c(slot: c_uint) -> c_int =
            "pnat_mode == PNAT_MODE_STOCK && (pstk_slot_mask >> (slot - 1) & 1u)";
        fn stock_fire_tick(i: c_uint) -> u64 = "pstk_fire_tick[i]";
        fn stock_fire_on_c(i: c_uint) -> c_int = "pstk_fire_on[i] != 0";
        fn stock_fire2_on_c(i: c_uint) -> c_int = "pstk_fire2_on[i] != 0";
        fn scan_long_on_c(slot: c_uint) -> c_int = "scl_mode_on(slot)";
        fn unguided_c(launcher: Address) -> c_int = "pfire_unguided(launcher)";
        fn replay_missiles_c() -> c_int = "(uirep_families & UIREP_FAMILY_MISSILES) != 0";
        fn replay_weapons_c() -> c_int = "(uirep_families & UIREP_FAMILY_WEAPONS) != 0";
        fn replay_slot_player(slot: c_uint) -> Address = "(unsigned char *)uirep_slot_player(slot)";
        fn aim_receipt_take() -> u64 = "paim_receipt_take()";
    }
    constants {
        PILOT_SLOTS = PILOT_SLOTS;
        PFIRE_GUNS = GUNS;
        PFIRE_DOMAIN = DOMAIN;
        PFIRE_PRIMARY = PRIMARY;
        PFIRE_SECONDARY = SECONDARY;
        PFIRE_SCANNING = SCANNING;
        PFIRE_AT_TARGET = AT_TARGET;
        PFIRE_AHEAD = AHEAD;
        PFIRE_OFF = mode::OFF;
        PFIRE_RECORD = mode::RECORD;
        PFIRE_SCRIPT = mode::SCRIPT;
        PFIRE_CONTROLLER = weapon::SHOOT_CONTROLLER;
        PFIRE_FIRING = weapon::IS_FIRING;
        PFIRE_LAST_SHOT = weapon::LAST_SHOT_TIME;
        PFIRE_MAGAZINE = weapon::MAGAZINE;
        PFIRE_FLAG = mindless_shoot_controller::TRIGGER;
        PFIRE_GROUPS = ship::proposed::PRIMARY_WEAPON_GROUPS;
        PFIRE_ACTIVE = defensible::ACTIVE_WEAPON_GROUPS;
        PFIRE_GROUPS2 = ship::proposed::SECONDARY_WEAPON_GROUPS;
        PFIRE_ACTIVE2 = ship::proposed::SECONDARY_ACTIVE_GROUP;
        PFIRE_SOFT_TARGET = player::proposed::SOFT_TARGET;
        PFIRE_WEAPON_VTABLE = weapon::global::VTABLE.rva;
        PFIRE_MINDLESS_VTABLE = mindless_shoot_controller::global::VTABLE.rva;
        PFIRE_PLAYER_VTABLE = player_shoot_controller::global::VTABLE.rva;
        PFIRE_PLAYER_BOMB_VTABLE = player_bomb_launcher_shoot_controller::global::VTABLE.rva;
        PFIRE_LAUNCHER_VTABLE = missile_launcher::global::VTABLE.rva;
        PFIRE_START = weapon::proposed::function::START_SHOOTING.rva;
        PFIRE_STOP = weapon::proposed::function::STOP_SHOOTING.rva;
        PFIRE_RELOAD = weapon::proposed::function::REFILL_MAGAZINE.rva;
        PFIRE_SHOOT_AT = weapon::proposed::function::SHOOT_AT.rva;
    }
    layouts {
        type pfire_gun = Gun { object: object, controller: controller, runtime: runtime, flag: flag, foreign: foreign,
                               groups: groups };
        type pfire_slot = FireSlot { count: count, leased: leased, empty: empty, group: group, guns: guns };
        type pfire_missile_slot = MissileSlot { count: count, shooting: shooting, group: group, target: target,
                                                launchers: launchers };
        type pfire_second_counts = SecondCounts { held: held, none: none, guns: guns, fired: fired, started: started,
                                                  launching: launching, no_target: no_target };
        type pfire_yields = Yields { other: other, captain: captain };
        type pfire_why_entry = WhyEntry { groups: groups, active: active, ids: ids, vtable: vtable, found: found,
                                          under: under };
    }
    c_includes {
        "players/slots/pilot_fire/c_kept_pins.h";
    }
    opaque {
        type pilot_slot = PilotSlot;
    }
}
